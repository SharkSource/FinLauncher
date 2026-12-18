//! Persistência em `%LOCALAPPDATA%\FinLauncher`.

use crate::atalho::Atalho;
use crate::catalogo::Item;
use crate::ordem::Ordem;
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::fs::File;
use std::io::Write;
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

impl Uso {
    fn registrar(&mut self) {
        self.vezes = self.vezes.saturating_add(1);
        self.ultimo = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |tempo| tempo.as_secs());
    }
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

const MAXIMO_DE_ARQUIVOS: usize = 200;

/// Tudo o que pertence ao usuário; o catálogo, ao contrário, pode ser refeito a qualquer momento.
#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(default)]
pub struct Usuario {
    pub atalho: Atalho,
    pub fechar_ao_abrir: bool,
    pub ordem: Ordem,
    pub exibicao: Exibicao,
    pub janela: Option<Janela>,
    /// Na ordem em que aparecem.
    pub favoritos: Vec<String>,
    /// Itens de fora das lojas que o usuário marcou como jogo.
    pub jogos: BTreeSet<String>,
    pub ocultos: BTreeSet<String>,
    pub categorias: BTreeMap<String, String>,
    pub usos: BTreeMap<String, Uso>,
    /// Por caminho completo; só os `MAXIMO_DE_ARQUIVOS` abertos por último.
    pub usos_de_arquivos: BTreeMap<String, Uso>,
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
            favoritos: Vec::new(),
            jogos: BTreeSet::new(),
            ocultos: BTreeSet::new(),
            categorias: BTreeMap::new(),
            usos: BTreeMap::new(),
            usos_de_arquivos: BTreeMap::new(),
            manuais: Vec::new(),
        }
    }
}

impl Usuario {
    pub fn registrar_uso(&mut self, id: &str) {
        self.usos.entry(id.to_owned()).or_default().registrar();
    }

    /// Os novos entram no fim, para os outros não mudarem de lugar.
    pub fn alternar_favorito(&mut self, id: &str) {
        let antes = self.favoritos.len();
        self.favoritos.retain(|outro| outro != id);
        if self.favoritos.len() == antes {
            self.favoritos.push(id.to_owned());
        }
    }

    /// Troca de lugar com o vizinho, sem contar os que não aparecem: ocultos ou desinstalados.
    pub fn mover_favorito(&mut self, id: &str, adiante: bool, existe: impl Fn(&str) -> bool) {
        let Some(posicao) = self.favoritos.iter().position(|outro| outro == id) else {
            return;
        };
        let aparece = |&i: &usize| {
            let outro = &self.favoritos[i];
            !self.ocultos.contains(outro) && existe(outro)
        };
        let vizinho = if adiante {
            (posicao + 1..self.favoritos.len()).find(aparece)
        } else {
            (0..posicao).rev().find(aparece)
        };
        if let Some(vizinho) = vizinho {
            self.favoritos.swap(posicao, vizinho);
        }
    }

    pub fn registrar_uso_de_arquivo(&mut self, caminho: &str) {
        let usos = &mut self.usos_de_arquivos;
        usos.entry(caminho.to_owned()).or_default().registrar();
        while usos.len() > MAXIMO_DE_ARQUIVOS {
            let antigo = usos
                .iter()
                .filter(|(outro, _)| *outro != caminho)
                .min_by_key(|(_, uso)| uso.ultimo)
                .map(|(outro, _)| outro.clone());
            match antigo {
                Some(antigo) => usos.remove(&antigo),
                None => break,
            };
        }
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
    ler(&arquivo_usuario()).unwrap_or_default()
}

pub fn catalogo() -> Vec<Item> {
    ler(&arquivo_catalogo()).unwrap_or_default()
}

pub fn salvar_catalogo(itens: &[Item]) -> io::Result<()> {
    salvar_se_mudou(&arquivo_catalogo(), &serde_json::to_vec(itens)?)
}

/// Sem mudanças, só renova a data, que indica quando foi a última varredura.
fn salvar_se_mudou(arquivo: &Path, bytes: &[u8]) -> io::Result<()> {
    if fs::read(arquivo).is_ok_and(|atual| atual == bytes) {
        File::options()
            .write(true)
            .open(arquivo)?
            .set_modified(SystemTime::now())
    } else {
        gravar(arquivo, bytes, false)
    }
}

pub fn lista_de_arquivos(disco: char) -> PathBuf {
    pasta().join(format!("arquivos-{disco}.txt"))
}

pub fn salvar_lista_de_arquivos(disco: char, lista: &str) -> io::Result<()> {
    salvar_se_mudou(&lista_de_arquivos(disco), lista.as_bytes())
}

/// Aberto sem compartilhamento por quem estiver listando os discos.
pub fn trava_dos_arquivos() -> PathBuf {
    let pasta = pasta();
    let _ = fs::create_dir_all(&pasta);
    pasta.join("arquivos.trava")
}

pub fn idade_do_catalogo() -> Option<Duration> {
    idade(&arquivo_catalogo())
}

/// Há quanto tempo o arquivo foi gravado; `None` se ainda não existe.
pub fn idade(arquivo: &Path) -> Option<Duration> {
    fs::metadata(arquivo)
        .and_then(|dados| dados.modified())
        .ok()
        .map(|data| data.elapsed().unwrap_or_default())
}

/// Relê, altera e grava os dados do usuário sob um mutex, pois a biblioteca e a busca rápida
/// são processos distintos e podem gravar ao mesmo tempo.
pub fn alterar(mudanca: impl FnOnce(&mut Usuario)) -> Usuario {
    let _trava = Trava::obter();
    alterar_arquivo(&arquivo_usuario(), mudanca)
}

fn alterar_arquivo(arquivo: &Path, mudanca: impl FnOnce(&mut Usuario)) -> Usuario {
    let lido = ler::<Usuario>(arquivo);
    let mut usuario = lido.as_ref().cloned().unwrap_or_default();
    mudanca(&mut usuario);
    let resultado = match lido {
        Ok(antes) if antes == usuario => Ok(()),
        Ok(_) => serde_json::to_vec(&usuario)
            .map_err(io::Error::from)
            .and_then(|bytes| gravar(arquivo, &bytes, true)),
        // Gravar agora trocaria os dados que não foram lidos por um arquivo quase vazio.
        Err(erro) => Err(erro),
    };
    if let Err(erro) = resultado {
        eprintln!("não foi possível gravar os dados do usuário: {erro}");
    }
    usuario
}

/// Um arquivo ausente vale o padrão; um que existe mas não pôde ser lido é erro.
fn ler<T: Default + DeserializeOwned>(arquivo: &Path) -> io::Result<T> {
    let bytes = match ler_com_paciencia(arquivo) {
        Ok(bytes) => bytes,
        Err(erro) if erro.kind() == io::ErrorKind::NotFound => return Ok(T::default()),
        Err(erro) => return Err(erro),
    };
    match serde_json::from_slice(&bytes) {
        Ok(valor) => Ok(valor),
        Err(erro) => {
            // Preserva o original em vez de sobrescrevê-lo na próxima gravação.
            eprintln!("{} ilegível: {erro}", arquivo.display());
            fs::rename(arquivo, arquivo.with_extension("json.corrompido"))?;
            Ok(T::default())
        }
    }
}

/// Antivírus e programas de backup prendem o arquivo por alguns milissegundos.
fn ler_com_paciencia(arquivo: &Path) -> io::Result<Vec<u8>> {
    for _ in 0..10 {
        match fs::read(arquivo) {
            Err(erro) if erro.kind() != io::ErrorKind::NotFound => {
                std::thread::sleep(Duration::from_millis(20));
            }
            resultado => return resultado,
        }
    }
    fs::read(arquivo)
}

/// Grava ao lado e renomeia. `duravel` espera o disco, para resistir a uma queda de energia.
fn gravar(arquivo: &Path, bytes: &[u8], duravel: bool) -> io::Result<()> {
    if let Some(pasta) = arquivo.parent() {
        fs::create_dir_all(pasta)?;
    }
    let temporario = arquivo.with_extension(format!("{}.tmp", std::process::id()));
    let resultado = File::create(&temporario)
        .and_then(|mut destino| {
            destino.write_all(bytes)?;
            if duravel { destino.sync_all() } else { Ok(()) }
        })
        .and_then(|()| fs::rename(&temporario, arquivo));
    if resultado.is_err() {
        let _ = fs::remove_file(&temporario);
    }
    resultado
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

    fn pasta_de_teste(nome: &str) -> PathBuf {
        let pasta = std::env::temp_dir().join(format!("finlauncher-{nome}-{}", std::process::id()));
        fs::create_dir_all(&pasta).unwrap();
        pasta
    }

    #[test]
    fn arquivo_ocupado_nao_perde_os_dados() {
        use std::os::windows::fs::OpenOptionsExt;
        let pasta = pasta_de_teste("ocupado");
        let arquivo = pasta.join("usuario.json");
        alterar_arquivo(&arquivo, |usuario| {
            usuario.alternar_favorito("a");
        });
        let original = fs::read(&arquivo).unwrap();
        // Outro programa com o arquivo aberto, sem compartilhar a leitura.
        let preso = File::options()
            .read(true)
            .share_mode(0x2 | 0x4)
            .open(&arquivo)
            .unwrap();
        alterar_arquivo(&arquivo, |usuario| usuario.fechar_ao_abrir = false);
        drop(preso);
        let depois = fs::read(&arquivo).unwrap();
        fs::remove_dir_all(&pasta).unwrap();
        assert_eq!(depois, original);
    }

    #[test]
    fn sem_mudanca_nao_regrava() {
        let pasta = pasta_de_teste("igual");
        let antigo = UNIX_EPOCH + Duration::from_secs(1_000_000_000);
        let envelhecer = |arquivo: &Path| {
            let arquivo = File::options().write(true).open(arquivo).unwrap();
            arquivo.set_modified(antigo).unwrap();
        };
        let data = |arquivo: &Path| fs::metadata(arquivo).unwrap().modified().unwrap();

        let usuario = pasta.join("usuario.json");
        alterar_arquivo(&usuario, |usuario| usuario.registrar_uso("a"));
        envelhecer(&usuario);
        alterar_arquivo(&usuario, |_| {});
        let intacto = data(&usuario);

        // O catálogo igual não é regravado, mas a data diz que ele foi conferido.
        let catalogo = pasta.join("catalogo.json");
        salvar_se_mudou(&catalogo, b"[]").unwrap();
        envelhecer(&catalogo);
        salvar_se_mudou(&catalogo, b"[]").unwrap();
        let (renovado, conteudo) = (data(&catalogo), fs::read(&catalogo).unwrap());
        fs::remove_dir_all(&pasta).unwrap();

        assert_eq!(intacto, antigo);
        assert!(renovado > antigo);
        assert_eq!(conteudo, b"[]");
    }

    #[test]
    fn arquivo_corrompido_e_preservado() {
        let pasta = pasta_de_teste("dados");
        let arquivo = pasta.join("usuario.json");
        fs::write(&arquivo, b"{quebrado").unwrap();
        let lido: Usuario = ler(&arquivo).unwrap();
        let preservado = fs::read(pasta.join("usuario.json.corrompido"));
        let ida_e_volta = {
            let mut usuario = Usuario::default();
            usuario.registrar_uso("a");
            gravar(&arquivo, &serde_json::to_vec(&usuario).unwrap(), true).unwrap();
            (ler::<Usuario>(&arquivo).unwrap(), usuario)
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
        assert_eq!(usuario.favoritos, ["x"]);
    }

    #[test]
    fn favoritos_mantem_a_ordem_escolhida() {
        let mut usuario = Usuario::default();
        for id in ["c", "sumiu", "a", "oculto", "b"] {
            usuario.alternar_favorito(id);
        }
        usuario.ocultos.insert("oculto".into());
        let existe = |id: &str| id != "sumiu";
        usuario.mover_favorito("b", false, existe);
        assert_eq!(usuario.favoritos, ["c", "sumiu", "b", "oculto", "a"]);
        usuario.mover_favorito("c", true, existe);
        assert_eq!(usuario.favoritos, ["b", "sumiu", "c", "oculto", "a"]);
        // Nas pontas, nada muda.
        usuario.mover_favorito("b", false, existe);
        usuario.mover_favorito("a", true, existe);
        usuario.alternar_favorito("sumiu");
        assert_eq!(usuario.favoritos, ["b", "c", "oculto", "a"]);
    }

    #[test]
    fn guarda_so_os_arquivos_mais_recentes() {
        let mut usuario = Usuario::default();
        for i in 0..MAXIMO_DE_ARQUIVOS {
            let uso = Uso {
                vezes: 9,
                ultimo: 1 + i as u64,
            };
            usuario.usos_de_arquivos.insert(format!("{i:03}"), uso);
        }
        usuario.registrar_uso_de_arquivo("novo");
        usuario.registrar_uso_de_arquivo("novo");
        assert_eq!(usuario.usos_de_arquivos.len(), MAXIMO_DE_ARQUIVOS);
        assert!(!usuario.usos_de_arquivos.contains_key("000"));
        assert_eq!(usuario.usos_de_arquivos["novo"].vezes, 2);
    }
}
