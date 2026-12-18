//! Escrita na área de transferência.

use std::time::Duration;
use windows::Win32::Foundation::{GlobalFree, HANDLE};
use windows::Win32::System::DataExchange::{
    CloseClipboard, EmptyClipboard, OpenClipboard, SetClipboardData,
};
use windows::Win32::System::Memory::{GMEM_MOVEABLE, GlobalAlloc, GlobalLock, GlobalUnlock};
use windows::Win32::System::Ole::CF_UNICODETEXT;
use windows::Win32::UI::Input::KeyboardAndMouse::GetActiveWindow;
use windows::core::{Error, Result};

/// Copia o texto. A thread que chama precisa ser a da janela ativa, que passa a ser a dona.
pub fn copiar(texto: &str) -> Result<()> {
    abrir()?;
    let resultado = unsafe { EmptyClipboard() }.and_then(|()| gravar(texto));
    let _ = unsafe { CloseClipboard() };
    resultado
}

/// Outro programa pode estar usando a área de transferência por um instante.
fn abrir() -> Result<()> {
    for _ in 0..9 {
        if unsafe { OpenClipboard(Some(GetActiveWindow())) }.is_ok() {
            return Ok(());
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    unsafe { OpenClipboard(Some(GetActiveWindow())) }
}

fn gravar(texto: &str) -> Result<()> {
    let letras: Vec<u16> = texto.encode_utf16().chain([0]).collect();
    unsafe {
        let memoria = GlobalAlloc(GMEM_MOVEABLE, size_of_val(&letras[..]))?;
        let destino = GlobalLock(memoria).cast::<u16>();
        if destino.is_null() {
            let erro = Error::from_thread();
            let _ = GlobalFree(Some(memoria));
            return Err(erro);
        }
        destino.copy_from_nonoverlapping(letras.as_ptr(), letras.len());
        // Devolve "erro" quando a última trava é solta, que é o caso normal.
        let _ = GlobalUnlock(memoria);
        // Daqui em diante, a memória é do Windows.
        match SetClipboardData(CF_UNICODETEXT.0.into(), Some(HANDLE(memoria.0))) {
            Ok(_) => Ok(()),
            Err(erro) => {
                let _ = GlobalFree(Some(memoria));
                Err(erro)
            }
        }
    }
}
