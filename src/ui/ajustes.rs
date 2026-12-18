use super::biblioteca::{Biblioteca, Mensagem};
use crate::atalho::Atalho;
use crate::dados::Usuario;
use windows_reactor::*;

pub fn ver(
    usuario: &Usuario,
    inicia_com_windows: bool,
    largura: f64,
    context: &ViewContext<Biblioteca>,
) -> View {
    let ocultos = usuario.ocultos.len();
    ScrollViewer::new()
        .content(
            StackPanel::new()
                .spacing(8.0)
                .width(largura.min(720.0))
                .horizontal_alignment(HorizontalAlignment::Left)
                .margin(Thickness::new(24.0, 0.0, 24.0, 24.0))
                .children((
                    cartao(
                        "Atalho da busca rápida",
                        "Funciona em qualquer lugar do Windows.",
                        ComboBox::new()
                            .width(210.0)
                            .automation_name("Atalho da busca rápida")
                            .items_source(Atalho::TODOS.map(Atalho::rotulo))
                            .selected_index(Atalho::TODOS.iter().position(|a| *a == usuario.atalho))
                            .on_selection_changed(context.callback(Mensagem::Atalho)),
                    ),
                    cartao(
                        "Iniciar com o Windows",
                        "Só o residente da bandeja é carregado; a janela abre quando você pedir.",
                        alternador(inicia_com_windows, "Iniciar com o Windows")
                            .on_toggled(context.callback(Mensagem::IniciarComWindows)),
                    ),
                    cartao(
                        "Fechar a biblioteca ao abrir um item",
                        "Devolve ao sistema a memória usada pela janela.",
                        alternador(
                            usuario.fechar_ao_abrir,
                            "Fechar a biblioteca ao abrir um item",
                        )
                        .on_toggled(context.callback(Mensagem::FecharAoAbrir)),
                    ),
                    cartao(
                        "Itens ocultos",
                        match ocultos {
                            0 => "Nenhum item oculto.".to_owned(),
                            1 => "1 item oculto.".to_owned(),
                            n => format!("{n} itens ocultos."),
                        },
                        Button::new()
                            .is_enabled(ocultos > 0)
                            .on_click(context.message(Mensagem::RestaurarOcultos))
                            .content("Mostrar todos"),
                    ),
                    cartao(
                        "Ícones e capas",
                        "Refaça as miniaturas se algum ícone estiver desatualizado.",
                        Button::new()
                            .on_click(context.message(Mensagem::Varrer { refazer: true }))
                            .content("Refazer"),
                    ),
                )),
        )
        .into()
}

fn alternador(ligado: bool, nome: &str) -> ToggleSwitch {
    ToggleSwitch::new()
        .is_on(ligado)
        .min_width(0.0)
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
        .padding(Thickness::xy(16.0, 12.0))
        .content(
            Grid::new()
                .columns([GridLength::STAR, GridLength::Auto])
                .column_spacing(16.0)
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
