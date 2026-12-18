//! Combinações oferecidas para o atalho global.

use serde::{Deserialize, Serialize};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    HOT_KEY_MODIFIERS, MOD_ALT, MOD_CONTROL, MOD_NOREPEAT, MOD_SHIFT, MOD_WIN,
};

#[derive(Clone, Copy, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
pub enum Atalho {
    #[default]
    CtrlAltEspaco,
    AltEspaco,
    CtrlShiftEspaco,
    WinAltEspaco,
    Nenhum,
}

const ESPACO: u32 = 0x20;

impl Atalho {
    pub const TODOS: [Self; 5] = [
        Self::CtrlAltEspaco,
        Self::AltEspaco,
        Self::CtrlShiftEspaco,
        Self::WinAltEspaco,
        Self::Nenhum,
    ];

    pub fn rotulo(self) -> &'static str {
        match self {
            Self::CtrlAltEspaco => "Ctrl + Alt + Espaço",
            Self::AltEspaco => "Alt + Espaço",
            Self::CtrlShiftEspaco => "Ctrl + Shift + Espaço",
            Self::WinAltEspaco => "Win + Alt + Espaço",
            Self::Nenhum => "Desativado",
        }
    }

    /// Modificadores e tecla virtual para o `RegisterHotKey`.
    pub fn teclas(self) -> Option<(HOT_KEY_MODIFIERS, u32)> {
        let modificadores = match self {
            Self::CtrlAltEspaco => MOD_CONTROL | MOD_ALT,
            Self::AltEspaco => MOD_ALT,
            Self::CtrlShiftEspaco => MOD_CONTROL | MOD_SHIFT,
            Self::WinAltEspaco => MOD_WIN | MOD_ALT,
            Self::Nenhum => return None,
        };
        Some((modificadores | MOD_NOREPEAT, ESPACO))
    }
}
