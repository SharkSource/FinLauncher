//! Consulta à versão mais recente no GitHub. Só acontece quando o usuário pede.

use serde::Deserialize;
use std::ffi::c_void;
use windows::Win32::Networking::WinHttp::{
    WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY, WINHTTP_FLAG_SECURE, WINHTTP_QUERY_FLAG_NUMBER,
    WINHTTP_QUERY_STATUS_CODE, WinHttpCloseHandle, WinHttpConnect, WinHttpOpen, WinHttpOpenRequest,
    WinHttpQueryHeaders, WinHttpReadData, WinHttpReceiveResponse, WinHttpSendRequest,
    WinHttpSetTimeouts,
};
use windows::core::{Error, PCWSTR, Result, w};

pub const ATUAL: &str = env!("CARGO_PKG_VERSION");
/// Fixa: nenhum endereço recebido pela rede é aberto.
pub const PAGINA: &str = "https://github.com/SharkSource/FinLauncher/releases/latest";
const TAMANHO_MAXIMO: usize = 1 << 20;

#[derive(Clone, Debug, Default, PartialEq)]
pub enum Situacao {
    #[default]
    Desconhecida,
    Verificando,
    EmDia,
    Nova(String),
    Falhou,
}

#[derive(Deserialize)]
struct Publicada {
    tag_name: String,
}

/// Espera a resposta da rede; chame fora da thread da interface.
pub fn verificar() -> Situacao {
    match baixar() {
        Ok(Some(resposta)) => comparar(ATUAL, &resposta),
        Ok(None) => Situacao::Falhou,
        Err(erro) => {
            eprintln!("não foi possível consultar a versão mais recente: {erro}");
            Situacao::Falhou
        }
    }
}

fn comparar(atual: &str, resposta: &[u8]) -> Situacao {
    let publicada = serde_json::from_slice::<Publicada>(resposta)
        .ok()
        .and_then(|publicada| versao(&publicada.tag_name));
    match (versao(atual), publicada) {
        (Some(atual), Some(nova)) if nova > atual => {
            Situacao::Nova(format!("{}.{}.{}", nova[0], nova[1], nova[2]))
        }
        (Some(_), Some(_)) => Situacao::EmDia,
        _ => Situacao::Falhou,
    }
}

fn versao(texto: &str) -> Option<[u32; 3]> {
    let mut numeros = texto.strip_prefix('v').unwrap_or(texto).split('.');
    let mut proximo = || numeros.next()?.parse().ok();
    let versao = [proximo()?, proximo()?, proximo()?];
    numeros.next().is_none().then_some(versao)
}

struct Conexao(*mut c_void);

impl Conexao {
    fn nova(ponteiro: *mut c_void) -> Result<Self> {
        if ponteiro.is_null() {
            Err(Error::from_thread())
        } else {
            Ok(Self(ponteiro))
        }
    }
}

impl Drop for Conexao {
    fn drop(&mut self) {
        let _ = unsafe { WinHttpCloseHandle(self.0) };
    }
}

/// O corpo da resposta; `None` quando o servidor não respondeu com sucesso.
fn baixar() -> Result<Option<Vec<u8>>> {
    unsafe {
        let sessao = Conexao::nova(WinHttpOpen(
            w!("FinLauncher"),
            WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY,
            PCWSTR::null(),
            PCWSTR::null(),
            0,
        ))?;
        WinHttpSetTimeouts(sessao.0, 10_000, 10_000, 10_000, 10_000)?;
        let servidor = Conexao::nova(WinHttpConnect(sessao.0, w!("api.github.com"), 443, 0))?;
        let pedido = Conexao::nova(WinHttpOpenRequest(
            servidor.0,
            w!("GET"),
            w!("/repos/SharkSource/FinLauncher/releases/latest"),
            PCWSTR::null(),
            PCWSTR::null(),
            std::ptr::null(),
            WINHTTP_FLAG_SECURE,
        ))?;
        WinHttpSendRequest(pedido.0, None, None, 0, 0, 0)?;
        WinHttpReceiveResponse(pedido.0, std::ptr::null_mut())?;

        let mut codigo = 0u32;
        let mut tamanho = size_of::<u32>() as u32;
        WinHttpQueryHeaders(
            pedido.0,
            WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER,
            PCWSTR::null(),
            Some((&raw mut codigo).cast()),
            &mut tamanho,
            std::ptr::null_mut(),
        )?;
        if codigo != 200 {
            return Ok(None);
        }
        let mut corpo = Vec::new();
        let mut bloco = [0u8; 8192];
        loop {
            let mut lidos = 0;
            WinHttpReadData(
                pedido.0,
                bloco.as_mut_ptr().cast(),
                bloco.len() as u32,
                &mut lidos,
            )?;
            if lidos == 0 {
                return Ok(Some(corpo));
            }
            corpo.extend_from_slice(&bloco[..lidos as usize]);
            if corpo.len() > TAMANHO_MAXIMO {
                return Ok(None);
            }
        }
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn compara_versoes_como_numeros() {
        let resposta = |tag: &str| format!(r#"{{"tag_name":"{tag}","outro":1}}"#).into_bytes();
        let nova = |versao: &str| Situacao::Nova(versao.into());
        assert_eq!(comparar("0.9.0", &resposta("v0.10.0")), nova("0.10.0"));
        assert_eq!(comparar("0.1.0", &resposta("v0.1.0")), Situacao::EmDia);
        assert_eq!(comparar("0.2.0", &resposta("v0.1.9")), Situacao::EmDia);
        for invalida in ["v1", "v1.2", "v1.2.3.4", "v1.2.3-beta", "<b>9.9.9</b>", ""] {
            assert_eq!(
                comparar("0.1.0", &resposta(invalida)),
                Situacao::Falhou,
                "{invalida}"
            );
        }
        assert_eq!(comparar("0.1.0", b"<html>"), Situacao::Falhou);
        assert!(versao(ATUAL).is_some());
    }
}
