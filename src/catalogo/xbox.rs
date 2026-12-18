//! Jogos do Xbox / Game Pass.
//!
//! Cada unidade com jogos tem um `.GamingRoot` que aponta a pasta deles, e cada jogo traz um
//! `MicrosoftGame.config` com a identidade do pacote. A abertura usa a entrada correspondente
//! do Menu Iniciar, cujo AUMID começa com essa identidade.

use std::collections::HashSet;
use std::fs;
use std::path::{Component, Path, PathBuf};
use windows::Win32::Storage::FileSystem::{GetDriveTypeW, GetLogicalDrives};
use windows::core::HSTRING;

const UNIDADE_FIXA: u32 = 3;

/// Nomes de identidade dos pacotes de jogos instalados.
pub fn identidades() -> HashSet<String> {
    let unidades = unsafe { GetLogicalDrives() };
    (0..26u8)
        .filter(|i| unidades & (1 << i) != 0)
        .map(|i| format!("{}:\\", char::from(b'A' + i)))
        .filter(|raiz| unsafe { GetDriveTypeW(&HSTRING::from(raiz)) } == UNIDADE_FIXA)
        .flat_map(|raiz| identidades_em(Path::new(&raiz)))
        .collect()
}

fn identidades_em(unidade: &Path) -> Vec<String> {
    let Some(pasta) = fs::read(unidade.join(".GamingRoot"))
        .ok()
        .and_then(|bytes| ler_raiz(&bytes))
    else {
        return Vec::new();
    };
    let Ok(jogos) = fs::read_dir(unidade.join(pasta)) else {
        return Vec::new();
    };
    jogos
        .flatten()
        .filter_map(|jogo| {
            let pasta = jogo.path();
            let config = fs::read_to_string(pasta.join(r"Content\MicrosoftGame.config"))
                .or_else(|_| fs::read_to_string(pasta.join("MicrosoftGame.config")))
                .ok()?;
            ler_identidade(&config)
        })
        .collect()
}

/// `RGBX`, um contador de 32 bits e o caminho relativo em UTF-16 terminado em zero.
fn ler_raiz(bytes: &[u8]) -> Option<PathBuf> {
    let unidades: Vec<u16> = bytes
        .strip_prefix(b"RGBX")?
        .get(4..)?
        .as_chunks::<2>()
        .0
        .iter()
        .map(|par| u16::from_le_bytes(*par))
        .take_while(|&c| c != 0)
        .collect();
    let caminho = String::from_utf16(&unidades).ok()?;
    let caminho = PathBuf::from(caminho.trim_start_matches('\\'));
    // Precisa continuar dentro da unidade: nada de `..`, outra unidade ou servidor.
    let interno = caminho
        .components()
        .all(|parte| matches!(parte, Component::Normal(_)));
    (interno && !caminho.as_os_str().is_empty()).then_some(caminho)
}

fn ler_identidade(xml: &str) -> Option<String> {
    let inicio = xml.find("<Identity")?;
    let etiqueta = &xml[inicio..];
    let etiqueta = &etiqueta[..etiqueta.find('>')?];
    let valor = etiqueta
        .split_whitespace()
        .find_map(|atributo| atributo.strip_prefix("Name=\""))?;
    let nome = &valor[..valor.find('"')?];
    (!nome.is_empty()).then(|| nome.to_owned())
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn le_o_gaming_root() {
        let mut bytes = b"RGBX\x01\0\0\0".to_vec();
        bytes.extend("XboxGames\0lixo".encode_utf16().flat_map(u16::to_le_bytes));
        assert_eq!(ler_raiz(&bytes), Some("XboxGames".into()));
        for fora in ["//servidor/jogos", "..\\x", "D:\\x", ""] {
            let mut bytes = b"RGBX\x01\0\0\0".to_vec();
            bytes.extend(fora.encode_utf16().flat_map(u16::to_le_bytes));
            assert_eq!(ler_raiz(&bytes), None, "{fora}");
        }
        assert_eq!(ler_raiz(b"RGBX"), None);
        assert_eq!(ler_raiz(b"outra coisa"), None);
    }

    #[test]
    fn le_a_identidade_do_pacote() {
        let xml = "<Game>\n<Identity Publisher=\"CN=X\"\n Name=\"Estudio.Jogo\" Version=\"1\"/>";
        assert_eq!(ler_identidade(xml).as_deref(), Some("Estudio.Jogo"));
        assert_eq!(ler_identidade("<Game/>"), None);
    }
}
