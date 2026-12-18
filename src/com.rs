use windows::Win32::System::Com::{
    COINIT_APARTMENTTHREADED, COINIT_DISABLE_OLE1DDE, CoInitializeEx, CoUninitialize,
};

/// Mantém o COM inicializado em STA na thread atual enquanto existir.
pub struct Apartamento(bool);

impl Apartamento {
    pub fn novo() -> Self {
        let resultado =
            unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE) };
        Self(resultado.is_ok())
    }
}

impl Drop for Apartamento {
    fn drop(&mut self) {
        if self.0 {
            unsafe { CoUninitialize() };
        }
    }
}
