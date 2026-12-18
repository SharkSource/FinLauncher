use crate::com::Apartamento;
use windows::Win32::Foundation::HWND;
use windows::Win32::System::Com::{CLSCTX_INPROC_SERVER, CoCreateInstance, CoTaskMemFree};
use windows::Win32::UI::Shell::{
    FOS_NODEREFERENCELINKS, FileOpenDialog, IFileOpenDialog, SIGDN_FILESYSPATH,
};

/// Abre o seletor de arquivos do Windows e bloqueia até a escolha.
///
/// Roda em uma thread própria, porque o diálogo exige STA e tem o próprio laço de mensagens. `dona` é o
/// identificador da janela que fica bloqueada enquanto isso, como inteiro para cruzar threads.
pub fn escolher_arquivo(dona: usize) -> Option<String> {
    std::thread::spawn(move || {
        let _com = Apartamento::novo();
        unsafe {
            let dialogo: IFileOpenDialog =
                CoCreateInstance(&FileOpenDialog, None, CLSCTX_INPROC_SERVER).ok()?;
            // Mantém o próprio .lnk, que guarda argumentos e ícone.
            let opcoes = dialogo.GetOptions().ok()?;
            dialogo.SetOptions(opcoes | FOS_NODEREFERENCELINKS).ok()?;
            dialogo.Show(Some(HWND(dona as *mut _))).ok()?;
            let escolhido = dialogo.GetResult().ok()?;
            let texto = escolhido.GetDisplayName(SIGDN_FILESYSPATH).ok()?;
            let caminho = texto.to_string().ok();
            CoTaskMemFree(Some(texto.0.cast()));
            caminho
        }
    })
    .join()
    .ok()
    .flatten()
}
