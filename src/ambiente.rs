//! Variáveis de ambiente do usuário, como o Explorer as entrega aos programas que abre.
//!
//! Sem isto, tudo o que o FinLauncher abre herdaria o ambiente de quem o iniciou: as variáveis de
//! um terminal (um `NO_COLOR` tira as cores de outros programas) ou um `PATH` de dias atrás.

use std::collections::HashSet;
use std::env;
use std::ffi::OsString;
use std::os::windows::ffi::OsStringExt;
use windows::Win32::Foundation::{CloseHandle, HANDLE};
use windows::Win32::Security::{TOKEN_DUPLICATE, TOKEN_QUERY};
use windows::Win32::System::Environment::{CreateEnvironmentBlock, DestroyEnvironmentBlock};
use windows::Win32::System::Threading::{GetCurrentProcess, OpenProcessToken};

/// Variáveis do próprio FinLauncher, que continuam valendo.
const PROPRIAS: &str = "FINLAUNCHER_";

/// Troca o ambiente deste processo pelo do usuário. Se o Windows não o fornecer, nada muda.
pub fn renovar() {
    let Some(novas) = do_usuario() else {
        return;
    };
    let chave = |nome: &OsString| nome.to_string_lossy().to_uppercase();
    let nomes: HashSet<String> = novas.iter().map(|(nome, _)| chave(nome)).collect();
    for (nome, _) in env::vars_os() {
        let chave = chave(&nome);
        // As que começam com "=" são internas do Windows.
        if !nomes.contains(&chave) && !chave.starts_with('=') && !chave.starts_with(PROPRIAS) {
            // No Windows, alterar o ambiente é seguro mesmo com outras threads.
            unsafe { env::remove_var(nome) };
        }
    }
    for (nome, valor) in novas {
        unsafe { env::set_var(nome, valor) };
    }
}

fn do_usuario() -> Option<Vec<(OsString, OsString)>> {
    unsafe {
        let mut credencial = HANDLE::default();
        OpenProcessToken(
            GetCurrentProcess(),
            TOKEN_QUERY | TOKEN_DUPLICATE,
            &mut credencial,
        )
        .ok()?;
        let mut bloco = std::ptr::null_mut();
        let criado = CreateEnvironmentBlock(&mut bloco, Some(credencial), false);
        let _ = CloseHandle(credencial);
        criado.ok()?;
        let variaveis = ler(bloco.cast());
        let _ = DestroyEnvironmentBlock(bloco);
        (!variaveis.is_empty()).then_some(variaveis)
    }
}

/// Lê um bloco de `NOME=valor` terminados em zero, com um zero a mais no fim.
///
/// # Safety
///
/// `bloco` precisa apontar para um bloco nesse formato.
unsafe fn ler(mut bloco: *const u16) -> Vec<(OsString, OsString)> {
    let mut variaveis = Vec::new();
    loop {
        let texto = unsafe {
            let tamanho = (0..).take_while(|&i| *bloco.add(i) != 0).count();
            let texto = std::slice::from_raw_parts(bloco, tamanho);
            bloco = bloco.add(tamanho + 1);
            texto
        };
        if texto.is_empty() {
            return variaveis;
        }
        if let Some(igual) = texto.iter().position(|&c| c == u16::from(b'='))
            && igual > 0
        {
            variaveis.push((
                OsString::from_wide(&texto[..igual]),
                OsString::from_wide(&texto[igual + 1..]),
            ));
        }
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn le_o_bloco_de_variaveis() {
        let bloco: Vec<u16> = "A=1\0=C:=C:\\x\0Ação=b=c\0Vazia=\0\0lixo"
            .encode_utf16()
            .collect();
        let lidas = unsafe { ler(bloco.as_ptr()) };
        let par = |nome: &str, valor: &str| (OsString::from(nome), OsString::from(valor));
        assert_eq!(lidas, [par("A", "1"), par("Ação", "b=c"), par("Vazia", "")]);
    }

    #[test]
    fn o_ambiente_do_usuario_nao_traz_o_do_processo() {
        // O Cargo define esta variável só para os testes.
        assert!(env::var_os("CARGO_MANIFEST_DIR").is_some());
        let variaveis = do_usuario().unwrap();
        let tem = |nome: &str| variaveis.iter().any(|(n, _)| n.eq_ignore_ascii_case(nome));
        assert!(!tem("CARGO_MANIFEST_DIR"));
        for nome in ["PATH", "USERPROFILE", "LOCALAPPDATA", "SystemRoot", "TEMP"] {
            assert!(tem(nome), "{nome}");
        }
    }
}
