#![windows_subsystem = "windows"]

#[cfg(not(target_pointer_width = "64"))]
compile_error!("o FinLauncher é distribuído somente em 64 bits");

mod abrir;
mod ambiente;
mod atalho;
mod busca;
mod catalogo;
mod categoria;
mod com;
mod comando;
mod dados;
mod imagens;
mod inicializacao;
mod ordem;
mod residente;
mod seletor;
mod ui;

use residente::Tela;

/// O mesmo executável tem dois papéis:
///
/// - sem argumentos ou com `--bandeja`, é o residente: Win32 puro, sem carregar o WinUI;
/// - com `--ui=...`, é uma janela WinUI, que devolve toda a memória ao ser fechada.
fn main() {
    let argumento = std::env::args().nth(1);
    match argumento.as_deref() {
        Some("--ui=biblioteca") => {
            ambiente::renovar();
            ui::biblioteca();
        }
        Some("--ui=busca") => {
            ambiente::renovar();
            ui::busca_rapida();
        }
        Some("--varrer") => diagnostico(),
        Some("--bandeja") => residente::executar(None),
        Some("--busca") => residente::executar(Some(Tela::Busca)),
        _ => residente::executar(Some(Tela::Biblioteca)),
    }
}

/// Varre as fontes e resume o resultado na saída padrão.
fn diagnostico() {
    let refazer = std::env::args().any(|argumento| argumento == "--refazer-imagens");
    let inicio = std::time::Instant::now();
    let itens = catalogo::varrer(dados::usuario().manuais, refazer);
    println!("{} itens em {:?}", itens.len(), inicio.elapsed());
    for item in itens {
        println!(
            "{:<11} {} {}",
            item.origem.rotulo(),
            if item.imagem.is_some() {
                "[img]"
            } else {
                "[ - ]"
            },
            item.nome
        );
    }
}
