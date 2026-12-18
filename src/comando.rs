//! Comandos digitados na busca rápida depois de `/`.
//!
//! Programas com janela, pastas, documentos e endereços abrem direto, como no Win + R. O resto
//! roda no PowerShell, em um terminal que continua aberto para mostrar o resultado.
//!
//! O que é digitado nunca é gravado: um comando pode conter senhas.

use crate::abrir;
use std::path::{Path, PathBuf};
use windows::Win32::Storage::FileSystem::{FILE_FLAGS_AND_ATTRIBUTES, SearchPathW};
use windows::Win32::System::Environment::ExpandEnvironmentStringsW;
use windows::Win32::UI::Shell::{SHGFI_EXETYPE, SHGetFileInfoW};
use windows::core::{HSTRING, Result};

/// O comando em "/comando"; `None` quando o texto é uma busca comum.
pub fn extrair(texto: &str) -> Option<&str> {
    Some(texto.trim_start().strip_prefix('/')?.trim())
}

pub fn executar(comando: &str, administrador: bool) -> Result<()> {
    let plano = planejar(&expandir(comando));
    let pasta = std::env::var("USERPROFILE").unwrap_or_default();
    abrir::executar(
        abrir::verbo(administrador),
        &plano.alvo,
        &plano.argumentos,
        &pasta,
    )
}

#[derive(Debug, PartialEq)]
struct Plano {
    alvo: String,
    argumentos: String,
}

fn planejar(comando: &str) -> Plano {
    let inteiro = comando.trim_matches('"');
    // Um caminho existente dispensa aspas, mesmo com espaços.
    let so_caminho = Path::new(inteiro).is_absolute() && Path::new(inteiro).exists();
    let (programa, argumentos) = if so_caminho {
        (inteiro, "")
    } else {
        separar(comando)
    };
    if e_endereco(programa) {
        return Plano {
            alvo: comando.to_owned(),
            argumentos: String::new(),
        };
    }
    // Com esses sinais, é o PowerShell que precisa interpretar a linha.
    let simples = !argumentos.contains([';', '|', '&', '<', '>', '$', '`', '(']);
    if simples
        && let Some(caminho) = localizar(programa)
        && abre_direto(&caminho)
    {
        return Plano {
            alvo: caminho.to_string_lossy().into_owned(),
            argumentos: argumentos.to_owned(),
        };
    }
    // Entre aspas, o PowerShell mostraria o caminho em vez de executá-lo.
    let linha = if so_caminho {
        format!("& '{}'", inteiro.replace('\'', "''"))
    } else if comando.starts_with('"') {
        format!("& {comando}")
    } else {
        comando.to_owned()
    };
    Plano {
        alvo: powershell().to_string_lossy().into_owned(),
        argumentos: format!("-NoLogo -NoExit -Command {}", citar(&linha)),
    }
}

/// Programa, sem as aspas, e o restante da linha.
fn separar(comando: &str) -> (&str, &str) {
    let partes = match comando.strip_prefix('"') {
        Some(resto) => resto.split_once('"'),
        None => comando.split_once(char::is_whitespace),
    };
    let (programa, argumentos) = partes.unwrap_or((comando, ""));
    (programa, argumentos.trim())
}

/// `https://…`, `ms-settings:display`, `shell:startup`. Uma letra só é uma unidade de disco.
fn e_endereco(programa: &str) -> bool {
    programa.split_once(':').is_some_and(|(esquema, resto)| {
        esquema.len() > 1
            && !resto.is_empty()
            && esquema.starts_with(|c: char| c.is_ascii_alphabetic())
            && esquema
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'+' | b'-' | b'.'))
    })
}

/// Procura só no `PATH`: a busca padrão do Windows começaria pela pasta atual.
fn localizar(programa: &str) -> Option<PathBuf> {
    let caminho = Path::new(programa);
    if caminho.is_absolute() {
        return caminho.exists().then(|| caminho.to_owned());
    }
    let pastas = HSTRING::from(std::env::var_os("PATH")?);
    let mut destino = [0u16; 1024];
    let tamanho = unsafe {
        SearchPathW(
            &pastas,
            &HSTRING::from(programa),
            &HSTRING::from(".exe"),
            Some(&mut destino),
            None,
        )
    } as usize;
    (1..destino.len())
        .contains(&tamanho)
        .then(|| String::from_utf16_lossy(&destino[..tamanho]).into())
}

fn abre_direto(caminho: &Path) -> bool {
    let extensao = caminho
        .extension()
        .map(|e| e.to_string_lossy().to_lowercase())
        .unwrap_or_default();
    match extensao.as_str() {
        _ if caminho.is_dir() => true,
        "exe" => tem_janela(caminho),
        "com" | "bat" | "cmd" | "ps1" => false,
        _ => true,
    }
}

/// Distingue programas com janela dos de console, que precisam de um terminal.
fn tem_janela(executavel: &Path) -> bool {
    let tipo = unsafe {
        SHGetFileInfoW(
            &HSTRING::from(executavel),
            FILE_FLAGS_AND_ATTRIBUTES(0),
            None,
            0,
            SHGFI_EXETYPE,
        )
    };
    // A palavra alta traz a versão do Windows, e é zero nos programas de console.
    (tipo >> 16) & 0xffff != 0
}

/// O PowerShell 7, se instalado, ou o que vem com o Windows.
fn powershell() -> PathBuf {
    localizar("pwsh").unwrap_or_else(|| {
        let windows = std::env::var_os("SystemRoot").unwrap_or_else(|| r"C:\Windows".into());
        Path::new(&windows).join(r"System32\WindowsPowerShell\v1.0\powershell.exe")
    })
}

/// Troca `%VARIAVEL%` pelo valor; o que não existe fica como está.
fn expandir(texto: &str) -> String {
    let origem = HSTRING::from(texto);
    let tamanho = unsafe { ExpandEnvironmentStringsW(&origem, None) } as usize;
    let mut destino = vec![0u16; tamanho];
    let escrito = unsafe { ExpandEnvironmentStringsW(&origem, Some(&mut destino)) } as usize;
    if escrito == 0 || escrito > tamanho {
        return texto.to_owned();
    }
    String::from_utf16_lossy(&destino[..escrito - 1])
}

/// Um único argumento pelas regras do `CommandLineToArgvW`: aspas e as barras antes delas são
/// escapadas.
fn citar(argumento: &str) -> String {
    let mut citado = String::from('"');
    let mut barras = 0;
    for letra in argumento.chars() {
        if letra == '"' {
            citado.extend(std::iter::repeat_n('\\', barras + 1));
        }
        barras = if letra == '\\' { barras + 1 } else { 0 };
        citado.push(letra);
    }
    citado.extend(std::iter::repeat_n('\\', barras));
    citado.push('"');
    citado
}

#[cfg(test)]
mod testes {
    use super::*;
    use windows::Win32::UI::Shell::CommandLineToArgvW;

    fn no_terminal(comando: &str) -> bool {
        planejar(comando)
            .argumentos
            .starts_with("-NoLogo -NoExit -Command ")
    }

    #[test]
    fn so_o_sinal_no_inicio_indica_comando() {
        assert_eq!(extrair("/ ping 1.1.1.1 "), Some("ping 1.1.1.1"));
        assert_eq!(extrair("  /dir"), Some("dir"));
        assert_eq!(extrair("/"), Some(""));
        assert_eq!(extrair("a / b"), None);
        assert_eq!(extrair("> ping"), None);
        assert_eq!(extrair("ping"), None);
    }

    #[test]
    fn programas_com_janela_abrem_direto() {
        let plano = planejar("notepad C:\\nota.txt");
        assert!(plano.alvo.to_lowercase().ends_with(r"\notepad.exe"));
        assert_eq!(plano.argumentos, r"C:\nota.txt");
        for direto in [
            "services.msc",
            "https://exemplo.com/?a=1&b=2",
            "ms-settings:display",
            r"C:\Windows",
            r"C:\Program Files",
            r#""C:\Program Files""#,
        ] {
            assert!(!no_terminal(direto), "{direto}");
        }
    }

    #[test]
    fn console_e_linhas_compostas_vao_para_o_terminal() {
        for terminal in [
            "ping 127.0.0.1",
            "ipconfig",
            "Get-ChildItem | Sort-Object Length",
            "notepad; dir",
            "notepad $HOME\\a.txt",
            "nao-existe-este-programa",
        ] {
            assert!(no_terminal(terminal), "{terminal}");
        }
        let citado = planejar(r#""C:\Windows\System32\ping.exe" 127.0.0.1"#);
        assert!(citado.argumentos.contains("-Command \"& "));
        let caminho = planejar(r"C:\Windows\System32\ping.exe");
        assert!(
            caminho
                .argumentos
                .ends_with(r#""& 'C:\Windows\System32\ping.exe'""#)
        );
    }

    #[test]
    fn expande_so_variaveis_existentes() {
        let windows = std::env::var("SystemRoot").unwrap();
        assert_eq!(expandir(r"%SystemRoot%\x ção"), format!(r"{windows}\x ção"));
        assert_eq!(expandir("dir | % { $_ } | % x"), "dir | % { $_ } | % x");
    }

    #[test]
    fn o_comando_chega_inteiro_como_um_argumento() {
        for comando in [
            "dir",
            r#"echo "a b" 'c'"#,
            r#"cd "C:\Program Files\""#,
            r"a\\b\",
            r#"x\"y\\"z"#,
            "",
        ] {
            let linha = HSTRING::from(format!("p.exe -Command {}", citar(comando)));
            let mut total = 0;
            let lidos: Vec<String> = unsafe {
                let partes = CommandLineToArgvW(&linha, &mut total);
                (0..total as usize)
                    .map(|i| (*partes.add(i)).to_string().unwrap())
                    .collect()
            };
            assert_eq!(lidos, ["p.exe", "-Command", comando]);
        }
    }
}
