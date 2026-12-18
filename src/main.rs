#![windows_subsystem = "windows"]

mod abrir;
mod acoes;
mod ambiente;
mod arquivos;
mod atalho;
mod atualizacao;
mod busca;
mod catalogo;
mod categoria;
mod com;
mod comando;
mod conta;
mod dados;
mod imagens;
mod inicializacao;
mod ordem;
mod residente;
mod seletor;
mod transferencia;
mod ui;
mod web;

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
        Some(arquivos::ARGUMENTO) => match std::env::args().nth(2) {
            Some(consulta) => diagnostico_de_arquivos(&consulta),
            None => arquivos::listar(),
        },
        Some("--bandeja") => residente::executar(None),
        Some("--busca") => residente::executar(Some(Tela::Busca)),
        _ => residente::executar(Some(Tela::Biblioteca)),
    }
}

/// Pesquisa nas listas já gravadas e mostra o resultado na saída padrão.
fn diagnostico_de_arquivos(consulta: &str) {
    let inicio = std::time::Instant::now();
    let listas = arquivos::carregar();
    let carregadas = inicio.elapsed();
    let inicio = std::time::Instant::now();
    let achados = arquivos::buscar(consulta, &listas, &Default::default(), 20);
    println!(
        "{} linhas carregadas em {carregadas:?}; pesquisa em {:?}",
        listas.iter().map(|l| l.lines().count()).sum::<usize>(),
        inicio.elapsed()
    );
    for achado in achados {
        println!("{}", achado.caminho().display());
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
