//! Ações do Windows oferecidas na busca rápida.

use std::os::windows::process::CommandExt;
use std::path::Path;
use std::process::Command;
use windows::Win32::System::Power::SetSuspendState;
use windows::Win32::System::Shutdown::LockWorkStation;
use windows::Win32::System::Threading::CREATE_NO_WINDOW;
use windows::Win32::UI::Shell::{
    SHERB_NOCONFIRMATION, SHERB_NOPROGRESSUI, SHEmptyRecycleBinW, SHQUERYRBINFO, SHQueryRecycleBinW,
};
use windows::core::PCWSTR;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Acao {
    Bloquear,
    Suspender,
    Reiniciar,
    Desligar,
    EsvaziarLixeira,
}

impl Acao {
    const TODAS: [Self; 5] = [
        Self::Bloquear,
        Self::Suspender,
        Self::Reiniciar,
        Self::Desligar,
        Self::EsvaziarLixeira,
    ];

    pub fn nome(self) -> &'static str {
        match self {
            Self::Bloquear => "Bloquear o computador",
            Self::Suspender => "Suspender o computador",
            Self::Reiniciar => "Reiniciar o computador",
            Self::Desligar => "Desligar o computador",
            Self::EsvaziarLixeira => "Esvaziar a lixeira",
        }
    }

    pub fn simbolo(self) -> &'static str {
        match self {
            Self::Bloquear => "\u{e72e}",
            Self::Suspender => "\u{e708}",
            Self::Reiniciar => "\u{e777}",
            Self::Desligar => "\u{e7e8}",
            Self::EsvaziarLixeira => "\u{e74d}",
        }
    }

    /// O que pode fechar programas ou apagar arquivos só acontece no segundo Enter.
    pub fn pede_confirmacao(self) -> bool {
        matches!(
            self,
            Self::Reiniciar | Self::Desligar | Self::EsvaziarLixeira
        )
    }

    fn termos(self) -> &'static [&'static str] {
        match self {
            Self::Bloquear => &["bloquear"],
            Self::Suspender => &["suspender", "dormir"],
            Self::Reiniciar => &["reiniciar"],
            Self::Desligar => &["desligar"],
            Self::EsvaziarLixeira => &["lixeira", "esvaziar lixeira", "esvaziar a lixeira"],
        }
    }

    pub fn executar(self) -> Result<(), String> {
        match self {
            Self::Bloquear => unsafe { LockWorkStation() }.map_err(|erro| erro.message()),
            Self::Suspender => match unsafe { SetSuspendState(0, 0, 0) } {
                0 => Err("O Windows não permitiu suspender o computador.".into()),
                _ => Ok(()),
            },
            Self::Reiniciar => encerrar(&["/r", "/t", "0"]),
            Self::Desligar => encerrar(&["/s", "/hybrid", "/t", "0"]),
            Self::EsvaziarLixeira => esvaziar_lixeira(),
        }
    }
}

/// As ações cujo nome começa com a consulta, já normalizada.
pub fn buscar(consulta: &str) -> impl Iterator<Item = Acao> {
    // Com menos letras, uma ação apareceria no meio de buscas comuns.
    let suficiente = consulta.chars().count() >= 3;
    Acao::TODAS.into_iter().filter(move |acao| {
        suficiente
            && acao
                .termos()
                .iter()
                .any(|termo| termo.starts_with(consulta))
    })
}

/// Sem `/f`, para que um programa com algo por salvar possa impedir.
fn encerrar(argumentos: &[&str]) -> Result<(), String> {
    let windows = std::env::var_os("SystemRoot").unwrap_or_else(|| r"C:\Windows".into());
    let resultado = Command::new(Path::new(&windows).join(r"System32\shutdown.exe"))
        .args(argumentos)
        .creation_flags(CREATE_NO_WINDOW.0)
        .status();
    match resultado {
        Ok(situacao) if situacao.success() => Ok(()),
        Ok(_) => Err("O Windows recusou o pedido.".into()),
        Err(erro) => Err(erro.to_string()),
    }
}

fn esvaziar_lixeira() -> Result<(), String> {
    let mut conteudo = SHQUERYRBINFO {
        cbSize: size_of::<SHQUERYRBINFO>() as u32,
        ..Default::default()
    };
    unsafe {
        // Esvaziar uma lixeira vazia é um erro para o Windows.
        if SHQueryRecycleBinW(PCWSTR::null(), &mut conteudo).is_ok() && conteudo.i64NumItems == 0 {
            return Err("A lixeira já está vazia.".into());
        }
        SHEmptyRecycleBinW(
            None,
            PCWSTR::null(),
            SHERB_NOCONFIRMATION | SHERB_NOPROGRESSUI,
        )
    }
    .map_err(|erro| erro.message())
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn encontra_pelo_comeco_do_nome() {
        let achar = |consulta| buscar(consulta).collect::<Vec<_>>();
        assert_eq!(achar("desl"), [Acao::Desligar]);
        assert_eq!(achar("lixeira"), [Acao::EsvaziarLixeira]);
        assert_eq!(achar("esvaziar l"), [Acao::EsvaziarLixeira]);
        assert_eq!(achar("dormir"), [Acao::Suspender]);
        for nada in ["", "de", "re", "computador", "desligar tudo"] {
            assert!(achar(nada).is_empty(), "{nada}");
        }
    }

    #[test]
    fn so_o_que_perde_algo_pede_confirmacao() {
        let pedem: Vec<_> = Acao::TODAS
            .into_iter()
            .filter(|acao| acao.pede_confirmacao())
            .collect();
        assert_eq!(
            pedem,
            [Acao::Reiniciar, Acao::Desligar, Acao::EsvaziarLixeira]
        );
    }
}
