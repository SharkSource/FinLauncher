use super::biblioteca::{Biblioteca, Mensagem};
use crate::atalho::Atalho;
use crate::atualizacao::{self, Situacao};
use crate::dados::Usuario;
use windows_reactor::*;

pub fn ver(
    usuario: &Usuario,
    inicia_com_windows: bool,
    situacao: &Situacao,
    largura: f64,
    context: &ViewContext<Biblioteca>,
) -> View {
    let ocultos = usuario.ocultos.len();
    ScrollViewer::new()
        .content(
            StackPanel::new()
                .spacing(8.0)
                .width(largura)
                .horizontal_alignment(HorizontalAlignment::Left)
                .margin(Thickness::new(24.0, 0.0, 24.0, 24.0))
                .children((
                    grupo("Abertura", 0.0),
                    cartao(
                        "Atalho da busca rápida",
                        "Abre a busca de qualquer lugar do Windows",
                        ComboBox::new()
                            .width(210.0)
                            .automation_name("Atalho da busca rápida")
                            .items_source(Atalho::TODOS.map(Atalho::rotulo))
                            .selected_index(Atalho::TODOS.iter().position(|a| *a == usuario.atalho))
                            .on_selection_changed(context.callback(Mensagem::Atalho)),
                    ),
                    cartao(
                        "Iniciar com o Windows",
                        "Deixa o atalho pronto assim que você liga o computador",
                        alternador(inicia_com_windows, "Iniciar com o Windows")
                            .on_toggled(context.callback(Mensagem::IniciarComWindows)),
                    ),
                    cartao(
                        "Fechar a biblioteca ao abrir um item",
                        "Libera a memória da janela enquanto você usa o item",
                        alternador(
                            usuario.fechar_ao_abrir,
                            "Fechar a biblioteca ao abrir um item",
                        )
                        .on_toggled(context.callback(Mensagem::FecharAoAbrir)),
                    ),
                    grupo("Biblioteca", 16.0),
                    cartao(
                        "Itens ocultos",
                        match ocultos {
                            0 => "Nenhum item oculto".to_owned(),
                            1 => "1 item oculto".to_owned(),
                            n => format!("{n} itens ocultos"),
                        },
                        Button::new()
                            .is_enabled(ocultos > 0)
                            .on_click(context.message(Mensagem::RestaurarOcultos))
                            .content("Mostrar todos"),
                    ),
                    cartao(
                        "Ícones e capas",
                        "Recarregue se alguma imagem estiver errada",
                        Button::new()
                            .on_click(context.message(Mensagem::Varrer { refazer: true }))
                            .content("Recarregar"),
                    ),
                    grupo("Sobre", 16.0),
                    versao(situacao, context),
                )),
        )
        .into()
}

fn versao(situacao: &Situacao, context: &ViewContext<Biblioteca>) -> View {
    let descricao = match situacao {
        Situacao::Desconhecida => "Consulta o GitHub só quando você pedir".to_owned(),
        Situacao::Verificando => "Verificando…".to_owned(),
        Situacao::EmDia => "Você já tem a versão mais recente".to_owned(),
        Situacao::Nova(versao) => format!("A versão {versao} está disponível"),
        Situacao::Falhou => "Não foi possível verificar. Confira a conexão e tente de novo".into(),
    };
    let (acao, rotulo) = match situacao {
        Situacao::Nova(_) => (Mensagem::BaixarAtualizacao, "Abrir a página"),
        _ => (Mensagem::VerificarAtualizacao, "Verificar atualizações"),
    };
    cartao(
        &format!("FinLauncher {}", atualizacao::ATUAL),
        descricao,
        Button::new()
            .is_enabled(*situacao != Situacao::Verificando)
            .on_click(context.message(acao))
            .content(rotulo),
    )
}

fn grupo(titulo: &str, acima: f64) -> TextBlock {
    TextBlock::new()
        .text(titulo)
        .font_weight(FontWeight::SEMI_BOLD)
        .margin(Thickness::new(0.0, acima, 0.0, 0.0))
        .automation_heading_level(AutomationHeadingLevel::Level2)
}

fn alternador(ligado: bool, nome: &str) -> ToggleSwitch {
    ToggleSwitch::new()
        .is_on(ligado)
        .min_width(0.0)
        // O controle reserva este espaço para um texto ao lado, que aqui não existe.
        .margin(Thickness::new(0.0, 0.0, -12.0, 0.0))
        .on_content("")
        .off_content("")
        .automation_name(nome)
}

fn cartao(titulo: &str, descricao: impl AsRef<str>, controle: impl Into<View>) -> View {
    Border::new()
        .background(ThemeBrush::CardBackground)
        .border_brush(ThemeBrush::CardStroke)
        .border_thickness(1.0)
        .corner_radius(4.0)
        .min_height(68.0)
        .padding(Thickness::xy(16.0, 12.0))
        .content(
            Grid::new()
                .columns([GridLength::STAR, GridLength::Auto])
                .column_spacing(16.0)
                .vertical_alignment(VerticalAlignment::Center)
                .children((
                    StackPanel::new()
                        .vertical_alignment(VerticalAlignment::Center)
                        .children((
                            TextBlock::new().text(titulo),
                            TextBlock::new()
                                .text(descricao)
                                .font_size(12.0)
                                .opacity(0.7)
                                .text_wrapping(TextWrapping::Wrap),
                        )),
                    Border::new()
                        .grid_column(1)
                        .vertical_alignment(VerticalAlignment::Center)
                        .content(controle),
                )),
        )
        .into()
}
