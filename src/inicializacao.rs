//! Início automático com o Windows (somente para o usuário atual).

use windows_registry::{CURRENT_USER, Result};

const CHAVE: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
const VALOR: &str = "FinLauncher";

pub fn ativa() -> bool {
    CURRENT_USER
        .open(CHAVE)
        .and_then(|chave| chave.get_string(VALOR))
        .is_ok()
}

pub fn definir(ativar: bool) -> Result<()> {
    let chave = CURRENT_USER.create(CHAVE)?;
    if ativar {
        let executavel = std::env::current_exe().unwrap_or_default();
        chave.set_string(VALOR, format!("\"{}\" --bandeja", executavel.display()))
    } else if ativa() {
        chave.remove_value(VALOR)
    } else {
        Ok(())
    }
}
