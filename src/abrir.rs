use crate::catalogo::Item;
use std::path::Path;
use windows::Win32::UI::Shell::{
    SEE_MASK_FLAG_NO_UI, SEE_MASK_NOASYNC, SHELLEXECUTEINFOW, ShellExecuteExW,
};
use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;
use windows::core::{HSTRING, PCWSTR, Result, w};

/// Abre o item pelo Shell, com o mesmo efeito do clique duplo no Explorer.
///
/// O verbo nulo é o padrão do item. "open" ignoraria a opção "Executar como administrador" dos
/// atalhos.
pub fn abrir(item: &Item, como_administrador: bool) -> Result<()> {
    executar(
        verbo(como_administrador),
        &item.alvo,
        &item.argumentos,
        &item.pasta,
    )
}

pub fn verbo(como_administrador: bool) -> PCWSTR {
    if como_administrador {
        w!("runas")
    } else {
        PCWSTR::null()
    }
}

/// Mostra o arquivo selecionado no Explorer.
pub fn mostrar_no_explorer(caminho: &Path) -> Result<()> {
    // Pelo nome só, o Shell poderia achar outro "explorer.exe" antes do verdadeiro.
    let windows = std::env::var_os("SystemRoot").unwrap_or_else(|| r"C:\Windows".into());
    executar(
        w!("open"),
        &Path::new(&windows).join("explorer.exe").to_string_lossy(),
        // Aspas não podem existir em nomes de arquivo do Windows.
        &format!("/select,\"{}\"", caminho.display()),
        "",
    )
}

pub fn executar(verbo: PCWSTR, alvo: &str, argumentos: &str, pasta: &str) -> Result<()> {
    let (alvo, argumentos, pasta) = (
        HSTRING::from(alvo),
        HSTRING::from(argumentos),
        HSTRING::from(pasta),
    );
    let opcional = |texto: &HSTRING| {
        if texto.is_empty() {
            PCWSTR::null()
        } else {
            PCWSTR(texto.as_ptr())
        }
    };
    let mut info = SHELLEXECUTEINFOW {
        cbSize: size_of::<SHELLEXECUTEINFOW>() as u32,
        // NOASYNC: este processo pode encerrar logo em seguida.
        fMask: SEE_MASK_NOASYNC | SEE_MASK_FLAG_NO_UI,
        lpVerb: verbo,
        lpFile: PCWSTR(alvo.as_ptr()),
        lpParameters: opcional(&argumentos),
        lpDirectory: opcional(&pasta),
        nShow: SW_SHOWNORMAL.0,
        ..Default::default()
    };
    unsafe { ShellExecuteExW(&mut info) }
}

/// O usuário recusou o pedido de elevação do Windows.
pub fn foi_cancelado(erro: &windows::core::Error) -> bool {
    erro.code() == windows::Win32::Foundation::ERROR_CANCELLED.to_hresult()
}
