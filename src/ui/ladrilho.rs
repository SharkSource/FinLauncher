//! Uma linha da grade. A lista virtualizada só materializa as linhas visíveis.

use super::miniatura;
use crate::catalogo::{Item, Origem};
use std::rc::Rc;
use windows_reactor::*;

pub const ESPACO: f64 = 8.0;

/// O que o usuário pediu para fazer com um item.
#[derive(Clone, Debug, PartialEq)]
pub enum Acao {
    Abrir,
    AbrirComoAdministrador,
    AlternarFavorito,
    AlternarJogo,
    Ocultar,
    MostrarNoExplorer,
    Remover,
    Categoria(Option<String>),
    NovaCategoria,
}

#[derive(Clone, Copy, PartialEq)]
pub enum Formato {
    Icone,
    Capa,
    /// Uma linha por item, na largura toda; a compacta não mostra a origem.
    Lista {
        compacta: bool,
    },
}

impl Formato {
    pub fn largura(self) -> f64 {
        match self {
            Self::Icone => 112.0,
            Self::Capa => 148.0,
            Self::Lista { .. } => f64::INFINITY,
        }
    }

    fn altura(self) -> f64 {
        match self {
            Self::Icone => 112.0,
            Self::Capa => 240.0,
            Self::Lista { .. } => 44.0,
        }
    }
}

#[derive(Clone, PartialEq)]
pub struct Ladrilho {
    pub item: Rc<Item>,
    pub favorito: bool,
    pub jogo: bool,
    pub categoria: String,
}

#[derive(Clone, PartialEq)]
pub struct Entrada {
    pub ladrilhos: Rc<[Ladrilho]>,
    pub categorias: Rc<[String]>,
    pub formato: Formato,
    pub ao_agir: Callback<(String, Acao)>,
}

pub struct Linha;

impl Component for Linha {
    type Input = Entrada;
    type Message = (usize, Acao);

    fn create(_: &Entrada, _: &ComponentContext<Self>) -> Self {
        Self
    }

    fn update(&mut self, (indice, acao): (usize, Acao), context: &ComponentContext<Self>) {
        let entrada = context.input();
        if let Some(ladrilho) = entrada.ladrilhos.get(indice) {
            entrada.ao_agir.call((ladrilho.item.id.clone(), acao));
        }
    }

    fn view(&self, entrada: &Entrada, context: &mut ViewContext<Self>) -> View {
        let context = &*context;
        let itens: Vec<View> = entrada
            .ladrilhos
            .iter()
            .enumerate()
            .map(|(indice, ladrilho)| ver(indice, ladrilho, entrada, context))
            .collect();
        if matches!(entrada.formato, Formato::Lista { .. }) {
            // Na vertical, o item ocupa a largura disponível.
            return StackPanel::new().children(itens).into();
        }
        StackPanel::new()
            .orientation(Orientation::Horizontal)
            .spacing(ESPACO)
            .margin(Thickness::new(0.0, 0.0, 0.0, ESPACO))
            .children(itens)
            .into()
    }
}

fn ver(
    indice: usize,
    ladrilho: &Ladrilho,
    entrada: &Entrada,
    context: &ViewContext<Linha>,
) -> View {
    let botao = match entrada.formato {
        Formato::Lista { compacta } => linha_da_lista(ladrilho, compacta),
        formato => ladrilho_da_grade(ladrilho, formato),
    }
    .style(ButtonStyle::Subtle)
    .height(entrada.formato.altura())
    .automation_name(&ladrilho.item.nome)
    .on_click(context.message((indice, Acao::Abrir)));
    // O menu fica na borda: em um botão, ele abriria com o clique esquerdo.
    Border::new()
        .content(botao)
        .menu(menu(indice, ladrilho, &entrada.categorias, context))
}

fn linha_da_lista(ladrilho: &Ladrilho, compacta: bool) -> Button {
    let item = &*ladrilho.item;
    let detalhe = |coluna: i32, texto: &str| {
        TextBlock::new()
            .grid_column(coluna)
            .text(texto)
            .font_size(12.0)
            .opacity(0.6)
            .vertical_alignment(VerticalAlignment::Center)
            .text_trimming(TextTrimming::CharacterEllipsis)
    };
    Button::new()
        .horizontal_alignment(HorizontalAlignment::Stretch)
        .horizontal_content_alignment(HorizontalAlignment::Stretch)
        .padding(Thickness::xy(8.0, 0.0))
        .content(
            Grid::new()
                .columns([
                    GridLength::Pixel(28.0),
                    GridLength::STAR,
                    GridLength::Pixel(120.0),
                    GridLength::Pixel(if compacta { 0.0 } else { 80.0 }),
                ])
                .column_spacing(12.0)
                .children((
                    Border::new()
                        .width(28.0)
                        .height(28.0)
                        .corner_radius(if item.capa { 4.0 } else { 0.0 })
                        .content(miniatura(
                            item.imagem.as_deref(),
                            28.0,
                            Stretch::UniformToFill,
                        )),
                    TextBlock::new()
                        .grid_column(1)
                        .text(&item.nome)
                        .vertical_alignment(VerticalAlignment::Center)
                        .text_trimming(TextTrimming::CharacterEllipsis),
                    detalhe(2, &ladrilho.categoria),
                    detalhe(3, if compacta { "" } else { item.origem.rotulo() }),
                )),
        )
}

fn ladrilho_da_grade(ladrilho: &Ladrilho, formato: Formato) -> Button {
    let item = &*ladrilho.item;
    let imagem = item.imagem.as_deref();
    let nome = TextBlock::new()
        .text(&item.nome)
        .font_size(12.0)
        .max_lines(2)
        .text_alignment(TextAlignment::Center)
        .text_wrapping(TextWrapping::Wrap)
        .text_trimming(TextTrimming::CharacterEllipsis);
    let conteudo = match formato {
        Formato::Icone | Formato::Lista { .. } => StackPanel::new().spacing(8.0).children((
            Border::new()
                .width(48.0)
                .height(48.0)
                .corner_radius(if item.capa { 6.0 } else { 0.0 })
                .content(miniatura(imagem, 48.0, Stretch::UniformToFill)),
            nome,
        )),
        Formato::Capa => StackPanel::new().spacing(8.0).children((
            Border::new()
                .width(132.0)
                .height(184.0)
                .corner_radius(6.0)
                .background(ThemeBrush::CardBackground)
                .content(if item.capa {
                    miniatura(imagem, 132.0, Stretch::UniformToFill)
                } else {
                    Border::new()
                        .width(64.0)
                        .height(64.0)
                        .content(miniatura(imagem, 64.0, Stretch::Uniform))
                        .into()
                }),
            nome,
        )),
    };
    Button::new()
        .width(formato.largura())
        .padding(8.0)
        .vertical_content_alignment(VerticalAlignment::Top)
        .content(conteudo)
}

fn menu(
    indice: usize,
    ladrilho: &Ladrilho,
    categorias: &Rc<[String]>,
    context: &ViewContext<Linha>,
) -> Menu {
    let item = &*ladrilho.item;
    let mut opcoes = vec![MenuItem::item("abrir", "Abrir")];
    // Apps empacotados (com "!" no AUMID) e URLs não aceitam elevação.
    let elevavel = matches!(item.origem, Origem::Aplicativo | Origem::Manual)
        && !item.alvo.contains('!')
        && !item.alvo.contains("://");
    if elevavel {
        opcoes.push(MenuItem::item("admin", "Executar como administrador"));
    }
    if item.caminho().is_some() {
        opcoes.push(MenuItem::item("explorer", "Mostrar no Explorador"));
    }
    opcoes.push(MenuItem::separator("s1"));
    opcoes.push(MenuItem::item(
        "favorito",
        if ladrilho.favorito {
            "Remover dos favoritos"
        } else {
            "Adicionar aos favoritos"
        },
    ));
    if !item.origem.e_jogo() {
        opcoes.push(MenuItem::item(
            "jogo",
            if ladrilho.jogo {
                "Desmarcar como jogo"
            } else {
                "Marcar como jogo"
            },
        ));
    }
    let mut submenu: Vec<MenuItem> = categorias
        .iter()
        .enumerate()
        .map(|(i, nome)| MenuItem::item(format!("categoria:{i}"), nome.as_str()))
        .collect();
    if !submenu.is_empty() {
        submenu.push(MenuItem::separator("s2"));
        submenu.push(MenuItem::item("sem-categoria", "Automática"));
    }
    submenu.push(MenuItem::item("nova-categoria", "Nova categoria…"));
    opcoes.push(MenuItem::submenu("categorias", "Categoria", submenu));
    opcoes.push(MenuItem::separator("s3"));
    opcoes.push(if item.origem == Origem::Manual {
        MenuItem::item("remover", "Remover do FinLauncher")
    } else {
        MenuItem::item("ocultar", "Ocultar")
    });

    let categorias = Rc::clone(categorias);
    Menu::new(
        opcoes,
        context.callback(move |chave: Key| {
            let acao = match chave.as_str().unwrap_or_default() {
                "admin" => Acao::AbrirComoAdministrador,
                "explorer" => Acao::MostrarNoExplorer,
                "favorito" => Acao::AlternarFavorito,
                "jogo" => Acao::AlternarJogo,
                "ocultar" => Acao::Ocultar,
                "remover" => Acao::Remover,
                "sem-categoria" => Acao::Categoria(None),
                "nova-categoria" => Acao::NovaCategoria,
                outra => match outra
                    .strip_prefix("categoria:")
                    .and_then(|i| categorias.get(i.parse::<usize>().ok()?))
                {
                    Some(nome) => Acao::Categoria(Some(nome.clone())),
                    None => Acao::Abrir,
                },
            };
            (indice, acao)
        }),
    )
}
