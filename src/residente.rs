//! Processo residente: ícone na bandeja e atalho global.
//!
//! Fica bloqueado em `GetMessageW`, sem timers nem threads, e só cria o processo da interface
//! quando alguém pede.

use crate::dados;
use std::cell::{Cell, RefCell};
use std::process::{Child, Command};
use windows::Win32::Foundation::{
    ERROR_ALREADY_EXISTS, GetLastError, HWND, LPARAM, LRESULT, POINT, WPARAM,
};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Threading::CreateMutexW;
use windows::Win32::UI::HiDpi::{
    DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2, SetProcessDpiAwarenessContext,
};
use windows::Win32::UI::Input::KeyboardAndMouse::{RegisterHotKey, UnregisterHotKey};
use windows::Win32::UI::Shell::{
    NIF_ICON, NIF_INFO, NIF_MESSAGE, NIF_SHOWTIP, NIF_TIP, NIIF_WARNING, NIM_ADD, NIM_DELETE,
    NIM_MODIFY, NIM_SETVERSION, NIN_SELECT, NOTIFYICON_VERSION_4, NOTIFYICONDATAW,
    Shell_NotifyIconW,
};
use windows::Win32::UI::WindowsAndMessaging::{
    AllowSetForegroundWindow, AppendMenuW, CreatePopupMenu, CreateWindowExW, DefWindowProcW,
    DestroyMenu, DestroyWindow, DispatchMessageW, EnumWindows, FindWindowW, GW_OWNER, GetCursorPos,
    GetMessageW, GetWindow, GetWindowThreadProcessId, HICON, IsIconic, IsWindowVisible, LoadIconW,
    MF_SEPARATOR, MF_STRING, MSG, PostMessageW, PostQuitMessage, RegisterClassW,
    RegisterWindowMessageW, SW_RESTORE, SendMessageW, SetForegroundWindow, ShowWindow,
    TPM_NONOTIFY, TPM_RETURNCMD, TPM_RIGHTBUTTON, TrackPopupMenu, WINDOW_EX_STYLE, WM_APP,
    WM_CLOSE, WM_CONTEXTMENU, WM_DESTROY, WM_HOTKEY, WM_NULL, WNDCLASSW, WS_OVERLAPPED,
};
use windows::core::{BOOL, PCWSTR, w};

const CLASSE: PCWSTR = w!("FinLauncher.Residente");
const WM_BANDEJA: u32 = WM_APP + 1;
const WM_ABRIR: u32 = WM_APP + 2;
const WM_RECARREGAR_ATALHO: u32 = WM_APP + 3;
const ID_ATALHO: i32 = 1;
const ID_ICONE: u32 = 1;

const MENU_BIBLIOTECA: i32 = 1;
const MENU_BUSCA: i32 = 2;
const MENU_SAIR: i32 = 3;

#[derive(Clone, Copy, PartialEq)]
pub enum Tela {
    Biblioteca,
    Busca,
}

thread_local! {
    static BIBLIOTECA: RefCell<Option<Child>> = const { RefCell::new(None) };
    static BUSCA: RefCell<Option<Child>> = const { RefCell::new(None) };
    static BARRA_RECRIADA: Cell<u32> = const { Cell::new(0) };
}

/// Torna este processo o residente ou, se já houver um, repassa a ele o pedido de abrir a tela.
pub fn executar(tela: Option<Tela>) {
    unsafe {
        let _unico = CreateMutexW(None, false, w!(r"Local\FinLauncher.Residente"));
        if GetLastError() == ERROR_ALREADY_EXISTS {
            if let (Some(tela), Some(janela)) = (tela, localizar()) {
                // Cede ao residente o direito de trazer a janela para a frente.
                let mut dono = 0;
                GetWindowThreadProcessId(janela, Some(&mut dono));
                let _ = AllowSetForegroundWindow(dono);
                let _ = PostMessageW(Some(janela), WM_ABRIR, WPARAM(tela as usize), LPARAM(0));
            }
            return;
        }
        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);

        let modulo = GetModuleHandleW(None).unwrap_or_default();
        RegisterClassW(&WNDCLASSW {
            lpfnWndProc: Some(procedimento),
            hInstance: modulo.into(),
            lpszClassName: CLASSE,
            ..Default::default()
        });
        // Janela comum, nunca exibida: as do tipo "message-only" não recebem `TaskbarCreated`.
        let Ok(janela) = CreateWindowExW(
            WINDOW_EX_STYLE::default(),
            CLASSE,
            w!("FinLauncher"),
            WS_OVERLAPPED,
            0,
            0,
            0,
            0,
            None,
            None,
            Some(modulo.into()),
            None,
        ) else {
            return;
        };
        BARRA_RECRIADA.set(RegisterWindowMessageW(w!("TaskbarCreated")));
        mostrar_icone(janela);
        if !registrar_atalho(janela) {
            avisar_atalho_ocupado(janela);
        }
        if let Some(tela) = tela {
            abrir(tela);
        }

        let mut mensagem = MSG::default();
        while GetMessageW(&mut mensagem, None, 0, 0).0 > 0 {
            DispatchMessageW(&mensagem);
        }
    }
}

/// Pede ao residente que releia o atalho. `false` se outro programa já usa a combinação.
pub fn recarregar_atalho() -> bool {
    localizar().is_none_or(
        |janela| unsafe { SendMessageW(janela, WM_RECARREGAR_ATALHO, None, None) }.0 != 0,
    )
}

fn localizar() -> Option<HWND> {
    unsafe { FindWindowW(CLASSE, None) }.ok()
}

extern "system" fn procedimento(janela: HWND, mensagem: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    match mensagem {
        WM_HOTKEY => alternar_busca(),
        WM_ABRIR if w.0 == Tela::Busca as usize => abrir(Tela::Busca),
        WM_ABRIR => abrir(Tela::Biblioteca),
        WM_RECARREGAR_ATALHO => return LRESULT(registrar_atalho(janela) as isize),
        WM_BANDEJA => match (l.0 & 0xffff) as u32 {
            NIN_SELECT => abrir(Tela::Biblioteca),
            WM_CONTEXTMENU => menu(janela),
            _ => {}
        },
        WM_DESTROY => unsafe {
            let _ = Shell_NotifyIconW(NIM_DELETE, &dados_do_icone(janela));
            PostQuitMessage(0);
        },
        // O Explorer reiniciou e perdeu todos os ícones da bandeja.
        outra if outra != 0 && outra == BARRA_RECRIADA.get() => mostrar_icone(janela),
        _ => return unsafe { DefWindowProcW(janela, mensagem, w, l) },
    }
    LRESULT(0)
}

fn registrar_atalho(janela: HWND) -> bool {
    unsafe {
        let _ = UnregisterHotKey(Some(janela), ID_ATALHO);
        dados::usuario()
            .atalho
            .teclas()
            .is_none_or(|(modificadores, tecla)| {
                RegisterHotKey(Some(janela), ID_ATALHO, modificadores, tecla).is_ok()
            })
    }
}

fn alternar_busca() {
    let aberta = BUSCA.with_borrow_mut(|processo| em_execucao(processo).map(janela_do_processo));
    match aberta {
        Some(Some(janela)) => unsafe {
            let _ = PostMessageW(Some(janela), WM_CLOSE, WPARAM(0), LPARAM(0));
        },
        // Ainda está iniciando.
        Some(None) => {}
        None => abrir(Tela::Busca),
    }
}

/// Traz a tela para a frente, criando o processo dela se necessário.
fn abrir(tela: Tela) {
    let (processo, argumento) = match tela {
        Tela::Biblioteca => (&BIBLIOTECA, "--ui=biblioteca"),
        Tela::Busca => (&BUSCA, "--ui=busca"),
    };
    processo.with_borrow_mut(|processo| {
        if let Some(id) = em_execucao(processo) {
            if let Some(janela) = janela_do_processo(id) {
                unsafe {
                    if IsIconic(janela).as_bool() {
                        let _ = ShowWindow(janela, SW_RESTORE);
                    }
                    let _ = SetForegroundWindow(janela);
                }
            }
            return;
        }
        *processo = std::env::current_exe()
            .and_then(|executavel| Command::new(executavel).arg(argumento).spawn())
            .ok();
    });
}

fn em_execucao(processo: &mut Option<Child>) -> Option<u32> {
    let filho = processo.as_mut()?;
    if matches!(filho.try_wait(), Ok(None)) {
        return Some(filho.id());
    }
    *processo = None;
    None
}

/// Janela principal visível de um processo.
fn janela_do_processo(id: u32) -> Option<HWND> {
    struct Procura {
        id: u32,
        janela: Option<HWND>,
    }
    extern "system" fn visitar(janela: HWND, dados: LPARAM) -> BOOL {
        unsafe {
            let procura = &mut *(dados.0 as *mut Procura);
            let mut dono = 0;
            GetWindowThreadProcessId(janela, Some(&mut dono));
            let principal = dono == procura.id
                && IsWindowVisible(janela).as_bool()
                && GetWindow(janela, GW_OWNER).is_err();
            if principal {
                procura.janela = Some(janela);
            }
            BOOL::from(!principal)
        }
    }
    let mut procura = Procura { id, janela: None };
    unsafe {
        let _ = EnumWindows(Some(visitar), LPARAM(&raw mut procura as isize));
    }
    procura.janela
}

fn menu(janela: HWND) {
    let escolha = unsafe {
        let Ok(menu) = CreatePopupMenu() else {
            return;
        };
        let _ = AppendMenuW(
            menu,
            MF_STRING,
            MENU_BIBLIOTECA as usize,
            w!("Abrir biblioteca"),
        );
        let _ = AppendMenuW(menu, MF_STRING, MENU_BUSCA as usize, w!("Busca rápida"));
        let _ = AppendMenuW(menu, MF_SEPARATOR, 0, None);
        let _ = AppendMenuW(menu, MF_STRING, MENU_SAIR as usize, w!("Sair"));
        let mut cursor = POINT::default();
        let _ = GetCursorPos(&mut cursor);
        // Sem estes dois passos, o menu não some ao clicar fora (comportamento documentado).
        let _ = SetForegroundWindow(janela);
        let escolha = TrackPopupMenu(
            menu,
            TPM_RETURNCMD | TPM_NONOTIFY | TPM_RIGHTBUTTON,
            cursor.x,
            cursor.y,
            None,
            janela,
            None,
        );
        let _ = PostMessageW(Some(janela), WM_NULL, WPARAM(0), LPARAM(0));
        let _ = DestroyMenu(menu);
        escolha.0
    };
    match escolha {
        MENU_BIBLIOTECA => abrir(Tela::Biblioteca),
        MENU_BUSCA => abrir(Tela::Busca),
        MENU_SAIR => sair(janela),
        _ => {}
    }
}

fn sair(janela: HWND) {
    for processo in [&BIBLIOTECA, &BUSCA] {
        let aberta = processo.with_borrow_mut(|p| em_execucao(p).and_then(janela_do_processo));
        if let Some(aberta) = aberta {
            unsafe {
                let _ = PostMessageW(Some(aberta), WM_CLOSE, WPARAM(0), LPARAM(0));
            }
        }
    }
    unsafe {
        let _ = DestroyWindow(janela);
    }
}

fn dados_do_icone(janela: HWND) -> NOTIFYICONDATAW {
    NOTIFYICONDATAW {
        cbSize: size_of::<NOTIFYICONDATAW>() as u32,
        hWnd: janela,
        uID: ID_ICONE,
        ..Default::default()
    }
}

fn mostrar_icone(janela: HWND) {
    let mut icone = dados_do_icone(janela);
    icone.uFlags = NIF_ICON | NIF_MESSAGE | NIF_TIP | NIF_SHOWTIP;
    icone.uCallbackMessage = WM_BANDEJA;
    icone.hIcon = icone_do_executavel();
    icone.szTip = em_utf16("FinLauncher");
    unsafe {
        let _ = Shell_NotifyIconW(NIM_ADD, &icone);
        icone.Anonymous.uVersion = NOTIFYICON_VERSION_4;
        let _ = Shell_NotifyIconW(NIM_SETVERSION, &icone);
    }
}

fn avisar_atalho_ocupado(janela: HWND) {
    let mut icone = dados_do_icone(janela);
    icone.uFlags = NIF_INFO;
    icone.dwInfoFlags = NIIF_WARNING;
    icone.szInfoTitle = em_utf16("Atalho indisponível");
    let texto = format!(
        "{} já está em uso por outro programa. Escolha outro nos ajustes do FinLauncher.",
        dados::usuario().atalho.rotulo()
    );
    icone.szInfo = em_utf16(&texto);
    unsafe {
        let _ = Shell_NotifyIconW(NIM_MODIFY, &icone);
    }
}

/// Ícone embutido no executável pelo `build.rs`, com o id 1.
pub fn icone_do_executavel() -> HICON {
    unsafe {
        GetModuleHandleW(None)
            .and_then(|modulo| {
                LoadIconW(Some(modulo.into()), PCWSTR(std::ptr::without_provenance(1)))
            })
            .unwrap_or_default()
    }
}

/// Texto terminado em zero, cortado se não couber. Devolve uma cópia porque, em 32 bits, os campos
/// de `NOTIFYICONDATAW` não são alinhados e não podem ser emprestados.
fn em_utf16<const N: usize>(texto: &str) -> [u16; N] {
    let mut destino = [0; N];
    for (destino, letra) in destino[..N - 1].iter_mut().zip(texto.encode_utf16()) {
        *destino = letra;
    }
    destino
}
