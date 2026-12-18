//! Uma linha da grade. A lista virtualizada só materializa as linhas visíveis.

use super::miniatura;
use crate::catalogo::{Item, Origem};
use std::rc::Rc;
use windows_reactor::*;

pub const ESPACO: f64 = 8.0;
/// A partir daqui o nome pode não caber em duas linhas, e uma dica o mostra inteiro.
const NOME_LONGO: usize = 20;

/// O que o usuário pediu para fazer com um item.
#[derive(Clone, Debug, PartialEq)]
pub enum Acao {
    Abrir,
    AbrirComoAdministrador,
    AlternarFavorito,
    MoverFavorito { adiante: bool },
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
    /// Menor largura de um item; as colunas dividem igualmente o que sobra.
    pub fn largura(self) -> f64 {
        match self {
            Self::Icone => 112.0,
            Self::Capa => 148.0,
            Self::Lista { .. } => f64::INFINITY,
        }
    }

    fn altura(self) -> f64 {
        match self {
            Self::Icone => 124.0,
            Self::Capa => 240.0,
            Self::Lista { .. } => 44.0,
        }
    }
}

#[derive(Clone, PartialEq)]
pub struct Ladrilho {
    pub item: Rc<Item>,
    pub favorito: bool,
    /// Se há vizinhos antes e depois com quem trocar de lugar.
    pub vizinhos: [bool; 2],
    /// Mostra a estrela mesmo sem o mouse em cima.
    pub estrela: bool,
    pub jogo: bool,
    pub categoria: String,
    /// A categoria foi escolhida pelo usuário.
    pub escolhida: bool,
}

#[derive(Clone, PartialEq)]
pub enum Fileira {
    Titulo(&'static str),
    Itens(Rc<[Ladrilho]>),
}

#[derive(Clone, PartialEq)]
pub struct Entrada {
    pub fileira: Fileira,
    pub colunas: usize,
    pub categorias: Rc<[String]>,
    pub formato: Formato,
    pub ao_agir: Callback<(String, Acao)>,
}

pub struct Linha {
    sob_o_mouse: Option<usize>,
}

#[derive(Clone)]
pub enum Evento {
    Agir(usize, Acao),
    Entrou(usize),
    Saiu(usize),
}

impl Component for Linha {
    type Input = Entrada;
    type Message = Evento;

    fn create(_: &Entrada, _: &ComponentContext<Self>) -> Self {
        Self { sob_o_mouse: None }
    }

    fn update(&mut self, evento: Evento, context: &ComponentContext<Self>) {
        match evento {
            Evento::Entrou(indice) => self.sob_o_mouse = Some(indice),
            Evento::Saiu(indice) => {
                if self.sob_o_mouse == Some(indice) {
                    self.sob_o_mouse = None;
                }
            }
            Evento::Agir(indice, acao) => {
                let entrada = context.input();
                if let Fileira::Itens(ladrilhos) = &entrada.fileira
                    && let Some(ladrilho) = ladrilhos.get(indice)
                {
                    entrada.ao_agir.call((ladrilho.item.id.clone(), acao));
                }
            }
        }
    }

    fn view(&self, entrada: &Entrada, context: &mut ViewContext<Self>) -> View {
        let context = &*context;
        let ladrilhos = match &entrada.fileira {
            Fileira::Itens(ladrilhos) => ladrilhos,
            Fileira::Titulo(titulo) => {
                return TextBlock::new()
                    .text(titulo)
                    .font_weight(FontWeight::SEMI_BOLD)
                    .margin(Thickness::new(8.0, 8.0, 0.0, 8.0))
                    .automation_heading_level(AutomationHeadingLevel::Level2)
                    .into();
            }
        };
        let abaixo = match entrada.formato {
            Formato::Lista { .. } => 0.0,
            _ => ESPACO,
        };
        Grid::new()
            .columns(vec![GridLength::STAR; entrada.colunas])
            .column_spacing(ESPACO)
            .margin(Thickness::new(0.0, 0.0, 0.0, abaixo))
            .children(
                ladrilhos
                    .iter()
                    .enumerate()
                    .map(|(indice, ladrilho)| self.ver(indice, ladrilho, entrada, context))
                    .collect::<Vec<View>>(),
            )
            .into()
    }
}

impl Linha {
    fn ver(
        &self,
        indice: usize,
        ladrilho: &Ladrilho,
        entrada: &Entrada,
        context: &ViewContext<Self>,
    ) -> View {
        let nome = &ladrilho.item.nome;
        let botao = match entrada.formato {
            Formato::Lista { compacta } => linha_da_lista(ladrilho, compacta),
            formato => ladrilho_da_grade(ladrilho, formato),
        }
        .style(ButtonStyle::Subtle)
        .horizontal_alignment(HorizontalAlignment::Stretch)
        .height(entrada.formato.altura())
        .automation_name(nome)
        .on_click(context.message(Evento::Agir(indice, Acao::Abrir)));
        let mut camadas: Vec<View> = vec![if nome.chars().count() > NOME_LONGO {
            botao.tooltip(nome)
        } else {
            botao.into()
        }];
        if ladrilho.estrela || self.sob_o_mouse == Some(indice) {
            camadas.push(estrela(indice, ladrilho, entrada.formato, context));
        }
        // O menu fica na borda: em um botão, ele abriria com o clique esquerdo.
        Border::new()
            .grid_column(indice as i32)
            .on_pointer_entered(context.callback(move |_: PointerEventInfo| Evento::Entrou(indice)))
            .on_pointer_exited(context.callback(move |_: PointerEventInfo| Evento::Saiu(indice)))
            .content(Grid::new().children(camadas))
            .menu(menu(
                indice,
                ladrilho,
                entrada.formato,
                &entrada.categorias,
                context,
            ))
    }
}

fn estrela(
    indice: usize,
    ladrilho: &Ladrilho,
    formato: Formato,
    context: &ViewContext<Linha>,
) -> View {
    let (glifo, dica) = if ladrilho.favorito {
        ("\u{e735}", "Remover dos favoritos")
    } else {
        ("\u{e734}", "Adicionar aos favoritos")
    };
    let vertical = match formato {
        Formato::Lista { .. } => VerticalAlignment::Center,
        _ => VerticalAlignment::Top,
    };
    Button::new()
        .style(ButtonStyle::Subtle)
        .width(32.0)
        .height(32.0)
        .padding(0.0)
        .margin(4.0)
        .horizontal_alignment(HorizontalAlignment::Right)
        .vertical_alignment(vertical)
        .automation_name(format!("{dica}: {}", ladrilho.item.nome))
        .on_click(context.message(Evento::Agir(indice, Acao::AlternarFavorito)))
        .content(FontIcon::new().glyph(glifo).font_size(14.0))
        .tooltip(dica)
}

fn linha_da_lista(ladrilho: &Ladrilho, compacta: bool) -> Button {
    let item = &*ladrilho.item;
    let detalhe = |coluna: i32, texto: &str| {
        TextBlock::new()
            .grid_column(coluna)
            .text(texto)
            .font_size(12.0)
            .opacity(0.7)
            .vertical_alignment(VerticalAlignment::Center)
            .text_trimming(TextTrimming::CharacterEllipsis)
    };
    Button::new()
        .horizontal_content_alignment(HorizontalAlignment::Stretch)
        .padding(Thickness::xy(8.0, 0.0))
        .content(
            Grid::new()
                .columns([
                    GridLength::Pixel(28.0),
                    GridLength::STAR,
                    GridLength::Pixel(112.0),
                    GridLength::Pixel(if compacta { 0.0 } else { 80.0 }),
                    // Lugar da estrela.
                    GridLength::Pixel(24.0),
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
        .max_width(132.0)
        .text_alignment(TextAlignment::Center)
        .text_wrapping(TextWrapping::Wrap)
        .text_trimming(TextTrimming::CharacterEllipsis);
    let conteudo = match formato {
        Formato::Icone | Formato::Lista { .. } => StackPanel::new().spacing(8.0).children((
            Border::new()
                .width(56.0)
                .height(56.0)
                .corner_radius(if item.capa { 8.0 } else { 0.0 })
                .content(miniatura(imagem, 56.0, Stretch::UniformToFill)),
            nome,
        )),
        Formato::Capa => StackPanel::new().spacing(8.0).children((
            Border::new()
                .width(132.0)
                .height(184.0)
                .corner_radius(8.0)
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
        .padding(8.0)
        .vertical_content_alignment(VerticalAlignment::Top)
        .content(conteudo)
}

fn menu(
    indice: usize,
    ladrilho: &Ladrilho,
    formato: Formato,
    categorias: &Rc<[String]>,
    context: &ViewContext<Linha>,
) -> Menu {
    let item = &*ladrilho.item;
    let mut opcoes = vec![MenuItem::item("abrir", "Abrir")];
    if item.aceita_administrador() {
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
    let [antes, depois] = match formato {
        Formato::Lista { .. } => ["Mover para cima", "Mover para baixo"],
        _ => ["Mover para a esquerda", "Mover para a direita"],
    };
    if ladrilho.vizinhos[0] {
        opcoes.push(MenuItem::item("antes", antes));
    }
    if ladrilho.vizinhos[1] {
        opcoes.push(MenuItem::item("depois", depois));
    }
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
    submenu.push(MenuItem::separator("s2"));
    if ladrilho.escolhida {
        submenu.push(MenuItem::item("sem-categoria", "Automática"));
    }
    submenu.push(MenuItem::item("nova-categoria", "Nova categoria…"));
    opcoes.push(MenuItem::submenu(
        "categorias",
        format!("Categoria: {}", ladrilho.categoria),
        submenu,
    ));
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
                "antes" => Acao::MoverFavorito { adiante: false },
                "depois" => Acao::MoverFavorito { adiante: true },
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
            Evento::Agir(indice, acao)
        }),
    )
}
