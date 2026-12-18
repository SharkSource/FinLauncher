//! Persistência em `%LOCALAPPDATA%\FinLauncher`.

use crate::atalho::Atalho;
use crate::catalogo::Item;
use crate::ordem::Ordem;
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use std::{fs, io};
use windows::Win32::Foundation::{CloseHandle, HANDLE};
use windows::Win32::System::Threading::{CreateMutexW, ReleaseMutex, WaitForSingleObject};
use windows::core::w;

#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq, Serialize)]
pub struct Uso {
    pub vezes: u32,
    pub ultimo: u64,
}

#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq, Serialize)]
#[serde(default)]
pub struct Janela {
    pub x: i32,
    pub y: i32,
    pub largura: i32,
    pub altura: i32,
    pub maximizada: bool,
}

#[derive(Clone, Copy, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
pub enum Exibicao {
    #[default]
    Grade,
    Lista,
}

/// Tudo o que pertence ao usuário; o catálogo, ao contrário, pode ser refeito a qualquer momento.
#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(default)]
pub struct Usuario {
    pub atalho: Atalho,
    pub fechar_ao_abrir: bool,
    pub ordem: Ordem,
    pub exibicao: Exibicao,
    pub janela: Option<Janela>,
    pub favoritos: BTreeSet<String>,
    /// Itens de fora das lojas que o usuário marcou como jogo.
    pub jogos: BTreeSet<String>,
    pub ocultos: BTreeSet<String>,
    pub categorias: BTreeMap<String, String>,
    pub usos: BTreeMap<String, Uso>,
    pub manuais: Vec<Item>,
}

impl Default for Usuario {
    fn default() -> Self {
        Self {
            atalho: Atalho::default(),
            fechar_ao_abrir: true,
            ordem: Ordem::default(),
            exibicao: Exibicao::default(),
            janela: None,
            favoritos: BTreeSet::new(),
            jogos: BTreeSet::new(),
            ocultos: BTreeSet::new(),
            categorias: BTreeMap::new(),
            usos: BTreeMap::new(),
            manuais: Vec::new(),
        }
    }
}

impl Usuario {
    pub fn registrar_uso(&mut self, id: &str) {
        let uso = self.usos.entry(id.to_owned()).or_default();
        uso.vezes = uso.vezes.saturating_add(1);
        uso.ultimo = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |tempo| tempo.as_secs());
    }
}

fn pasta() -> PathBuf {
    std::env::var_os("FINLAUNCHER_DADOS")
        .map(PathBuf::from)
        .or_else(|| Some(PathBuf::from(std::env::var_os("LOCALAPPDATA")?).join("FinLauncher")))
        .unwrap_or_else(|| std::env::temp_dir().join("FinLauncher"))
}

pub fn pasta_imagens() -> PathBuf {
    pasta().join("imagens")
}

fn arquivo_usuario() -> PathBuf {
    pasta().join("usuario.json")
}

fn arquivo_catalogo() -> PathBuf {
    pasta().join("catalogo.json")
}

pub fn usuario() -> Usuario {
    ler(&arquivo_usuario())
}

pub fn catalogo() -> Vec<Item> {
    ler(&arquivo_catalogo())
}

pub fn salvar_catalogo(itens: &[Item]) -> io::Result<()> {
    gravar(&arquivo_catalogo(), &itens)
}

/// Há quanto tempo o catálogo foi gravado; `None` se ainda não existe.
pub fn idade_do_catalogo() -> Option<Duration> {
    fs::metadata(arquivo_catalogo())
        .and_then(|dados| dados.modified())
        .ok()
        .map(|data| data.elapsed().unwrap_or_default())
}

/// Relê, altera e grava os dados do usuário sob um mutex, pois a biblioteca e a busca rápida
/// são processos distintos e podem gravar ao mesmo tempo.
pub fn alterar(mudanca: impl FnOnce(&mut Usuario)) -> Usuario {
    let _trava = Trava::obter();
    let arquivo = arquivo_usuario();
    let mut usuario = ler(&arquivo);
    mudanca(&mut usuario);
    if let Err(erro) = gravar(&arquivo, &usuario) {
        eprintln!("não foi possível gravar os dados do usuário: {erro}");
    }
    usuario
}

fn ler<T: Default + DeserializeOwned>(arquivo: &Path) -> T {
    let Ok(bytes) = fs::read(arquivo) else {
        return T::default();
    };
    serde_json::from_slice(&bytes).unwrap_or_else(|erro| {
        // Preserva o original em vez de sobrescrevê-lo na próxima gravação.
        eprintln!("{} ilegível: {erro}", arquivo.display());
        let _ = fs::rename(arquivo, arquivo.with_extension("json.corrompido"));
        T::default()
    })
}

fn gravar<T: Serialize>(arquivo: &Path, valor: &T) -> io::Result<()> {
    if let Some(pasta) = arquivo.parent() {
        fs::create_dir_all(pasta)?;
    }
    let temporario = arquivo.with_extension(format!("{}.tmp", std::process::id()));
    fs::write(&temporario, serde_json::to_vec(valor)?)?;
    fs::rename(temporario, arquivo)
}

struct Trava(Option<HANDLE>);

impl Trava {
    fn obter() -> Self {
        unsafe {
            let mutex = CreateMutexW(None, false, w!(r"Local\FinLauncher.Dados")).ok();
            if let Some(mutex) = mutex {
                WaitForSingleObject(mutex, 2000);
            }
            Self(mutex)
        }
    }
}

impl Drop for Trava {
    fn drop(&mut self) {
        if let Some(mutex) = self.0 {
            unsafe {
                let _ = ReleaseMutex(mutex);
                let _ = CloseHandle(mutex);
            }
        }
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn arquivo_corrompido_e_preservado() {
        let pasta = std::env::temp_dir().join(format!("finlauncher-dados-{}", std::process::id()));
        fs::create_dir_all(&pasta).unwrap();
        let arquivo = pasta.join("usuario.json");
        fs::write(&arquivo, b"{quebrado").unwrap();
        let lido: Usuario = ler(&arquivo);
        let preservado = fs::read(pasta.join("usuario.json.corrompido"));
        let ida_e_volta = {
            let mut usuario = Usuario::default();
            usuario.registrar_uso("a");
            gravar(&arquivo, &usuario).unwrap();
            (ler::<Usuario>(&arquivo), usuario)
        };
        fs::remove_dir_all(&pasta).unwrap();
        assert_eq!(lido, Usuario::default());
        assert_eq!(preservado.unwrap(), b"{quebrado");
        assert_eq!(ida_e_volta.0, ida_e_volta.1);
    }

    #[test]
    fn campos_ausentes_usam_o_padrao() {
        let usuario: Usuario = serde_json::from_str(r#"{"favoritos":["x"]}"#).unwrap();
        assert!(usuario.fechar_ao_abrir);
        assert!(usuario.favoritos.contains("x"));
    }
}
