use super::ajustes;
use super::ladrilho::{Acao, ESPACO, Entrada, Formato, Ladrilho, Linha};
use crate::atalho::Atalho;
use crate::catalogo::{self, Item, Origem};
use crate::categoria::{self, Categoria};
use crate::dados::{self, Exibicao, Janela, Usuario};
use crate::ordem::Ordem;
use crate::{abrir, busca, inicializacao, residente, seletor};
use std::cell::Cell;
use std::collections::BTreeSet;
use std::rc::Rc;
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::UI::Shell::{DefSubclassProc, SetWindowSubclass};
use windows::Win32::UI::WindowsAndMessaging::{
    ICON_BIG, ICON_SMALL, SW_HIDE, SendMessageW, ShowWindow, WM_CLOSE, WM_SETICON,
};
use windows_reactor::*;

const PAINEL: f64 = 200.0;
const PAINEL_COMPACTO: f64 = 48.0;
const LARGURA_COMPACTA: f64 = 720.0;
const MARGEM: f64 = 24.0;

thread_local! {
    static POSICAO: Cell<Option<Janela>> = const { Cell::new(None) };
    static JANELA: Cell<HWND> = const { Cell::new(HWND(std::ptr::null_mut())) };
}

pub fn executar() {
    if let Err(erro) = App::run_component::<Biblioteca>(()) {
        eprintln!("a biblioteca terminou com erro: {erro}");
    }
    salvar_posicao();
}

fn salvar_posicao() {
    if let Some(posicao) = POSICAO.get() {
        dados::alterar(|usuario| usuario.janela = Some(posicao));
    }
}

#[derive(Clone, Debug, PartialEq)]
enum Secao {
    Todos,
    Favoritos,
    Recentes,
    Jogos,
    Categoria(String),
    Ajustes,
}

impl Secao {
    const CATEGORIA: &str = "categoria:";

    fn etiqueta(&self) -> String {
        match self {
            Self::Todos => "todos".into(),
            Self::Favoritos => "favoritos".into(),
            Self::Recentes => "recentes".into(),
            Self::Jogos => "jogos".into(),
            Self::Ajustes => "ajustes".into(),
            Self::Categoria(nome) => format!("{}{nome}", Self::CATEGORIA),
        }
    }

    fn de_etiqueta(etiqueta: &str) -> Self {
        match etiqueta {
            "favoritos" => Self::Favoritos,
            "recentes" => Self::Recentes,
            "jogos" => Self::Jogos,
            "ajustes" => Self::Ajustes,
            outra => match outra.strip_prefix(Self::CATEGORIA) {
                Some(nome) => Self::Categoria(nome.into()),
                None => Self::Todos,
            },
        }
    }

    fn titulo(&self) -> &str {
        match self {
            Self::Todos => "Tudo",
            Self::Favoritos => "Favoritos",
            Self::Recentes => "Recentes",
            Self::Jogos => "Jogos",
            Self::Ajustes => "Ajustes",
            Self::Categoria(nome) => nome,
        }
    }

    fn formato(&self) -> Formato {
        match self {
            Self::Jogos => Formato::Capa,
            _ => Formato::Icone,
        }
    }

    fn contem(&self, item: &Item, usuario: &Usuario) -> bool {
        match self {
            Self::Todos => true,
            Self::Favoritos => usuario.favoritos.contains(&item.id),
            Self::Recentes => usuario.usos.contains_key(&item.id),
            Self::Jogos => categoria::e_jogo(item, usuario),
            Self::Categoria(nome) => categoria::vigente(item, usuario) == nome,
            Self::Ajustes => false,
        }
    }

    fn vazio(&self) -> &'static str {
        match self {
            Self::Favoritos => {
                "Clique com o botão direito em um item para adicioná-lo aos favoritos."
            }
            Self::Recentes => "O que você abrir pelo FinLauncher aparece aqui.",
            Self::Jogos => {
                "Nenhum jogo foi encontrado. Para incluir um, clique com o botão direito no item e escolha “Marcar como jogo”."
            }
            Self::Categoria(_) => "Esta categoria está vazia.",
            _ => {
                "Nada por aqui ainda. Arraste um programa, um atalho ou uma pasta para esta janela."
            }
        }
    }
}

#[derive(Clone, PartialEq)]
enum Dialogo {
    Adicionar { nome: String, alvo: String },
    Categoria { id: String, nome: String },
}

#[derive(Clone)]
pub enum Mensagem {
    Nada,
    Secao(Option<String>),
    Filtro(String),
    AbrirPrimeiro,
    LimparFiltro,
    Tamanho(WindowSize),
    Agir((String, Acao)),
    Varrer { refazer: bool },
    Varrido(Vec<Item>),
    Soltar(DroppedData),
    Adicionar,
    Procurar,
    Procurado(Option<String>),
    CampoNome(String),
    CampoAlvo(String),
    Dialogo(ContentDialogResult),
    Atalho(Option<usize>),
    Ordem(Option<usize>),
    AlternarExibicao,
    Origem(Option<Origem>),
    Categoria(Option<String>),
    IniciarComWindows(bool),
    FecharAoAbrir(bool),
    RestaurarOcultos,
    FecharAviso,
}

pub struct Biblioteca {
    itens: Vec<Rc<Item>>,
    /// Nomes normalizados, na mesma ordem de `itens`.
    chaves: Vec<String>,
    usuario: Usuario,
    /// Categorias em uso, para a navegação.
    categorias: Vec<String>,
    /// Categorias oferecidas no menu dos itens.
    opcoes: Rc<[String]>,
    secao: Secao,
    filtro: String,
    /// Origem escolhida no filtro; `None` mostra todas.
    origem: Option<Origem>,
    /// Origens presentes na seção atual.
    origens: Vec<Origem>,
    /// Categoria escolhida no filtro; `None` mostra todas.
    categoria: Option<String>,
    /// Categorias presentes na seção atual.
    categorias_da_secao: Vec<String>,
    total: usize,
    largura: f64,
    linhas: Rc<[Rc<[Ladrilho]>]>,
    revisao: u64,
    varredura: Option<ComponentTask>,
    seletor: Option<ComponentTask>,
    dialogo: Option<Dialogo>,
    aviso: Option<String>,
    inicia_com_windows: bool,
    campo_busca: ElementRef<TextBox>,
    posicao_inicial: Option<WindowPlacement>,
}

impl Component for Biblioteca {
    type Input = ();
    type Message = Mensagem;

    fn create(_: &(), context: &ComponentContext<Self>) -> Self {
        let usuario = dados::usuario();
        let posicao_inicial = usuario
            .janela
            .filter(|janela| janela.largura > 0 && janela.altura > 0)
            .map(|janela| WindowPlacement {
                x: janela.x,
                y: janela.y,
                width: janela.largura,
                height: janela.altura,
                maximized: janela.maximizada,
            });
        let mut biblioteca = Self {
            itens: Vec::new(),
            chaves: Vec::new(),
            usuario,
            categorias: Vec::new(),
            opcoes: Rc::new([]),
            secao: Secao::Todos,
            filtro: String::new(),
            origem: None,
            origens: Vec::new(),
            categoria: None,
            categorias_da_secao: Vec::new(),
            total: 0,
            largura: 1000.0,
            linhas: Rc::new([]),
            revisao: 0,
            varredura: None,
            seletor: None,
            dialogo: None,
            aviso: None,
            inicia_com_windows: inicializacao::ativa(),
            campo_busca: ElementRef::new(),
            posicao_inicial,
        };
        // O cache aparece de imediato; a varredura corrige o que mudou desde a última vez.
        biblioteca.receber(dados::catalogo());
        biblioteca.varrer(false, context);
        let _ = context.run_window(|janela| {
            preparar_janela(HWND(janela.as_raw()));
            Mensagem::Nada
        });
        biblioteca
    }

    fn update(&mut self, mensagem: Mensagem, context: &ComponentContext<Self>) {
        match mensagem {
            Mensagem::Nada => {}
            Mensagem::Secao(etiqueta) => {
                if let Some(etiqueta) = etiqueta {
                    let secao = Secao::de_etiqueta(&etiqueta);
                    if secao != self.secao {
                        self.secao = secao;
                        self.origem = None;
                        self.categoria = None;
                        self.recalcular();
                    }
                }
            }
            Mensagem::Filtro(texto) => {
                if texto != self.filtro {
                    self.filtro = texto;
                    if self.secao == Secao::Ajustes && !self.filtro.is_empty() {
                        self.secao = Secao::Todos;
                    }
                    self.recalcular();
                }
            }
            Mensagem::LimparFiltro => {
                self.filtro.clear();
                self.recalcular();
            }
            Mensagem::AbrirPrimeiro => {
                let primeiro = self.linhas.first().and_then(|linha| linha.first());
                if let Some(id) = primeiro.map(|ladrilho| ladrilho.item.id.clone()) {
                    self.agir(id, Acao::Abrir, context);
                }
            }
            Mensagem::Tamanho(tamanho) => {
                let antes = (self.colunas(), self.formato());
                self.largura = tamanho.width;
                if (self.colunas(), self.formato()) != antes {
                    self.recalcular();
                }
            }
            Mensagem::Agir((id, acao)) => self.agir(id, acao, context),
            Mensagem::Varrer { refazer } => self.varrer(refazer, context),
            Mensagem::Varrido(itens) => {
                self.varredura = None;
                let iguais = itens.len() == self.itens.len()
                    && itens
                        .iter()
                        .zip(&self.itens)
                        .all(|(novo, atual)| *novo == **atual);
                if !iguais {
                    self.receber(itens);
                }
            }
            Mensagem::Soltar(dados) => {
                let novos: Vec<Item> = match dados {
                    DroppedData::StorageItems(itens) => itens
                        .iter()
                        .filter_map(|item| Item::manual("", &item.path))
                        .collect(),
                    DroppedData::Text(texto) if e_url(&texto) => {
                        Item::manual("", &texto).into_iter().collect()
                    }
                    _ => Vec::new(),
                };
                self.adicionar(novos, context);
            }
            Mensagem::Adicionar => {
                self.dialogo = Some(Dialogo::Adicionar {
                    nome: String::new(),
                    alvo: String::new(),
                });
            }
            Mensagem::Procurar => {
                let dona = JANELA.get().0 as usize;
                self.seletor = Some(context.spawn_background(move |_| {
                    Mensagem::Procurado(seletor::escolher_arquivo(dona))
                }));
            }
            Mensagem::Procurado(escolhido) => {
                self.seletor = None;
                if let (Some(caminho), Some(Dialogo::Adicionar { nome, alvo })) =
                    (escolhido, &mut self.dialogo)
                {
                    if nome.is_empty()
                        && let Some(item) = Item::manual("", &caminho)
                    {
                        *nome = item.nome;
                    }
                    *alvo = caminho;
                }
            }
            Mensagem::CampoNome(texto) => {
                if let Some(Dialogo::Adicionar { nome, .. } | Dialogo::Categoria { nome, .. }) =
                    &mut self.dialogo
                {
                    *nome = texto;
                }
            }
            Mensagem::CampoAlvo(texto) => {
                if let Some(Dialogo::Adicionar { alvo, .. }) = &mut self.dialogo {
                    *alvo = texto;
                }
            }
            Mensagem::Dialogo(resultado) => {
                let dialogo = self.dialogo.take();
                if resultado != ContentDialogResult::Primary {
                    return;
                }
                match dialogo {
                    Some(Dialogo::Adicionar { nome, alvo }) => {
                        self.adicionar(Item::manual(&nome, &alvo).into_iter().collect(), context);
                    }
                    Some(Dialogo::Categoria { id, nome }) => {
                        let nome = nome.trim();
                        if !nome.is_empty() {
                            // Reaproveita a existente, ainda que escrita de outro jeito.
                            let chave = busca::normalizar(nome);
                            let existente = self
                                .opcoes
                                .iter()
                                .find(|outra| busca::normalizar(outra) == chave);
                            let nome = existente.map_or_else(|| nome.to_owned(), String::clone);
                            self.agir(id, Acao::Categoria(Some(nome)), context);
                        }
                    }
                    None => {}
                }
            }
            Mensagem::Atalho(indice) => {
                let Some(&atalho) = indice.and_then(|i| Atalho::TODOS.get(i)) else {
                    return;
                };
                if atalho == self.usuario.atalho {
                    return;
                }
                self.usuario = dados::alterar(|usuario| usuario.atalho = atalho);
                self.aviso = (!residente::recarregar_atalho())
                    .then(|| format!("{} já está em uso por outro programa.", atalho.rotulo()));
            }
            Mensagem::Ordem(indice) => {
                if let Some(&ordem) = indice.and_then(|i| Ordem::TODAS.get(i))
                    && ordem != self.usuario.ordem
                {
                    self.usuario = dados::alterar(|usuario| usuario.ordem = ordem);
                    self.recalcular();
                }
            }
            Mensagem::AlternarExibicao => {
                self.usuario = dados::alterar(|usuario| {
                    usuario.exibicao = match usuario.exibicao {
                        Exibicao::Grade => Exibicao::Lista,
                        Exibicao::Lista => Exibicao::Grade,
                    };
                });
                self.recalcular();
            }
            Mensagem::Origem(origem) => {
                if origem != self.origem {
                    self.origem = origem;
                    self.recalcular();
                }
            }
            Mensagem::Categoria(categoria) => {
                if categoria != self.categoria {
                    self.categoria = categoria;
                    self.recalcular();
                }
            }
            Mensagem::IniciarComWindows(ativar) => {
                if ativar != self.inicia_com_windows {
                    match inicializacao::definir(ativar) {
                        Ok(()) => self.inicia_com_windows = ativar,
                        Err(erro) => self.aviso = Some(erro.message()),
                    }
                }
            }
            Mensagem::FecharAoAbrir(fechar) => {
                if fechar != self.usuario.fechar_ao_abrir {
                    self.usuario = dados::alterar(|usuario| usuario.fechar_ao_abrir = fechar);
                }
            }
            Mensagem::RestaurarOcultos => {
                self.usuario = dados::alterar(|usuario| usuario.ocultos.clear());
                self.recalcular();
            }
            Mensagem::FecharAviso => self.aviso = None,
        }
    }

    fn view(&self, _: &(), context: &mut ViewContext<Self>) -> View {
        let mut aparencia = WindowVisuals::new()
            .backdrop(SystemBackdrop::Mica)
            .client_size(1000.0, 680.0)
            .constraints(WindowConstraints {
                min_width: Some(480.0),
                min_height: Some(360.0),
                ..Default::default()
            });
        if let Some(posicao) = self.posicao_inicial {
            aparencia = aparencia.initial_placement(posicao);
        }
        context.window_title("FinLauncher");
        context.window_visuals(aparencia);
        context.on_window_size(context.callback(Mensagem::Tamanho));
        context.on_window_placement(context.callback(|posicao: WindowPlacement| {
            POSICAO.set(Some(Janela {
                x: posicao.x,
                y: posicao.y,
                largura: posicao.width,
                altura: posicao.height,
                maximizada: posicao.maximized,
            }));
            Mensagem::Nada
        }));
        let campo = self.campo_busca.clone();
        context.use_effect("foco", (), move || {
            let _ = campo.request_focus();
            None
        });

        let context = &*context;
        Grid::new()
            .rows([GridLength::Auto, GridLength::STAR])
            .children((
                TitleBar::new()
                    .title("FinLauncher")
                    .icon(Icon::image_data(super::logotipo()))
                    .preferred_height(WindowTitleBarHeight::Tall)
                    .content(self.campo(context)),
                Border::new()
                    .grid_row(1)
                    .background(Color::transparent())
                    // Nada é copiado: "copiar" é só a operação que toda origem oferece.
                    .drop_policy(
                        DragDropPolicy::new()
                            .storage_items(
                                DragDropAction::new(DragDropOperation::Copy)
                                    .caption("Adicionar ao FinLauncher"),
                            )
                            .text(
                                DragDropAction::new(DragDropOperation::Copy)
                                    .caption("Adicionar endereço"),
                            ),
                    )
                    .on_drop(context.callback(Mensagem::Soltar))
                    .content(self.navegacao(context)),
            ))
            .content_dialog(self.ver_dialogo(context))
    }
}

impl Biblioteca {
    fn receber(&mut self, itens: Vec<Item>) {
        self.chaves = itens
            .iter()
            .map(|item| busca::normalizar(&item.nome))
            .collect();
        self.itens = itens.into_iter().map(Rc::new).collect();
        self.recalcular();
    }

    fn varrer(&mut self, refazer: bool, context: &ComponentContext<Self>) {
        let manuais = self.usuario.manuais.clone();
        self.varredura = Some(
            context
                .spawn_background(move |_| Mensagem::Varrido(catalogo::varrer(manuais, refazer))),
        );
    }

    fn adicionar(&mut self, novos: Vec<Item>, context: &ComponentContext<Self>) {
        if novos.is_empty() {
            self.aviso = Some("Não há nada que o FinLauncher possa abrir nesse item.".into());
            return;
        }
        self.usuario = dados::alterar(|usuario| {
            for novo in novos {
                usuario.ocultos.remove(&novo.id);
                usuario.manuais.retain(|item| item.id != novo.id);
                usuario.manuais.push(novo);
            }
        });
        self.varrer(false, context);
    }

    fn agir(&mut self, id: String, acao: Acao, context: &ComponentContext<Self>) {
        let Some(item) = self.itens.iter().find(|item| item.id == id).cloned() else {
            return;
        };
        match acao {
            Acao::Abrir | Acao::AbrirComoAdministrador => {
                match abrir::abrir(&item, acao == Acao::AbrirComoAdministrador) {
                    Ok(()) => {
                        self.usuario = dados::alterar(|usuario| usuario.registrar_uso(&id));
                        if self.usuario.fechar_ao_abrir {
                            let _ = context.close_window();
                        }
                    }
                    Err(erro) if abrir::foi_cancelado(&erro) => return,
                    Err(erro) => {
                        self.aviso = Some(format!("{}: {}", item.nome, erro.message()));
                        return;
                    }
                }
            }
            Acao::MostrarNoExplorer => {
                if let Err(erro) = abrir::mostrar_no_explorer(&item) {
                    self.aviso = Some(erro.message());
                }
                return;
            }
            Acao::NovaCategoria => {
                self.dialogo = Some(Dialogo::Categoria {
                    id,
                    nome: String::new(),
                });
                return;
            }
            Acao::AlternarFavorito => {
                self.usuario = dados::alterar(|usuario| {
                    if !usuario.favoritos.remove(&id) {
                        usuario.favoritos.insert(id);
                    }
                });
            }
            Acao::AlternarJogo => {
                self.usuario = dados::alterar(|usuario| categoria::alternar_jogo(&item, usuario));
            }
            Acao::Ocultar => {
                self.usuario = dados::alterar(|usuario| {
                    usuario.ocultos.insert(id);
                });
            }
            Acao::Categoria(nome) => {
                self.usuario = dados::alterar(|usuario| match nome {
                    Some(nome) => {
                        usuario.categorias.insert(id, nome);
                    }
                    None => {
                        usuario.categorias.remove(&id);
                    }
                });
            }
            Acao::Remover => {
                self.usuario = dados::alterar(|usuario| {
                    usuario.manuais.retain(|item| item.id != id);
                    usuario.favoritos.remove(&id);
                    usuario.jogos.remove(&id);
                    usuario.categorias.remove(&id);
                    usuario.usos.remove(&id);
                });
                let restantes = self
                    .itens
                    .iter()
                    .filter(|outro| outro.id != item.id)
                    .map(|item| (**item).clone())
                    .collect();
                self.receber(restantes);
                self.varrer(false, context);
                return;
            }
        }
        self.recalcular();
    }

    fn painel(&self) -> f64 {
        if self.largura < LARGURA_COMPACTA {
            PAINEL_COMPACTO
        } else {
            PAINEL
        }
    }

    /// Largura útil do conteúdo.
    fn disponivel(&self) -> f64 {
        (self.largura - self.painel() - 2.0 * MARGEM).max(0.0)
    }

    fn formato(&self) -> Formato {
        match self.usuario.exibicao {
            Exibicao::Grade => self.secao.formato(),
            Exibicao::Lista => Formato::Lista {
                compacta: self.largura < LARGURA_COMPACTA,
            },
        }
    }

    fn colunas(&self) -> usize {
        let ladrilho = self.formato().largura() + ESPACO;
        (((self.disponivel() + ESPACO) / ladrilho) as usize).max(1)
    }

    /// A seção "Recentes" tem ordem própria.
    fn ordem(&self) -> Ordem {
        if self.secao == Secao::Recentes {
            Ordem::Recentes
        } else {
            self.usuario.ordem
        }
    }

    /// Refaz a lista visível. Chamado só quando algo que a afeta muda.
    fn recalcular(&mut self) {
        let usuario = &self.usuario;
        let mut opcoes: BTreeSet<&str> = Categoria::TODAS.map(Categoria::rotulo).into();
        opcoes.extend(usuario.categorias.values().map(String::as_str));
        self.opcoes = categoria::ordenar(&opcoes).into();

        let em_uso: BTreeSet<&str> = self
            .itens
            .iter()
            .filter(|item| !usuario.ocultos.contains(&item.id))
            .map(|item| categoria::vigente(item, usuario))
            .collect();
        self.categorias = categoria::ordenar(&em_uso);
        // "Jogos" já tem a própria seção.
        self.categorias
            .retain(|nome| nome != Categoria::Jogos.rotulo());
        if let Secao::Categoria(nome) = &self.secao
            && !self.categorias.contains(nome)
        {
            self.secao = Secao::Todos;
        }

        let na_secao: Vec<usize> = (0..self.itens.len())
            .filter(|&i| {
                let item = &self.itens[i];
                self.secao.contem(item, usuario) && !usuario.ocultos.contains(&item.id)
            })
            .collect();
        self.origens = Origem::TODAS
            .into_iter()
            .filter(|origem| na_secao.iter().any(|&i| self.itens[i].origem == *origem))
            .collect();
        if self
            .origem
            .is_some_and(|origem| !self.origens.contains(&origem))
        {
            self.origem = None;
        }
        let presentes: BTreeSet<&str> = na_secao
            .iter()
            .map(|&i| categoria::vigente(&self.itens[i], usuario))
            .collect();
        self.categorias_da_secao = categoria::ordenar(&presentes);
        if self
            .categoria
            .as_ref()
            .is_some_and(|nome| !self.categorias_da_secao.contains(nome))
        {
            self.categoria = None;
        }
        let filtrados = na_secao.into_iter().filter(|&i| {
            let item = &self.itens[i];
            self.origem.is_none_or(|origem| item.origem == origem)
                && self
                    .categoria
                    .as_ref()
                    .is_none_or(|nome| categoria::vigente(item, usuario) == nome)
        });
        let visiveis: Vec<usize> = if self.filtro.trim().is_empty() {
            let mut visiveis: Vec<usize> = filtrados.collect();
            self.ordem().aplicar(&mut visiveis, &self.itens, usuario);
            visiveis
        } else {
            let candidatos = filtrados.map(|i| (i, &*self.itens[i], self.chaves[i].as_str()));
            busca::buscar(&self.filtro, candidatos, usuario, usize::MAX)
        };
        self.total = visiveis.len();
        self.linhas = visiveis
            .chunks(self.colunas())
            .map(|linha| {
                linha
                    .iter()
                    .map(|&i| Ladrilho {
                        favorito: usuario.favoritos.contains(&self.itens[i].id),
                        jogo: categoria::e_jogo(&self.itens[i], usuario),
                        categoria: categoria::vigente(&self.itens[i], usuario).to_owned(),
                        item: Rc::clone(&self.itens[i]),
                    })
                    .collect()
            })
            .collect();
        self.revisao += 1;
    }

    fn campo(&self, context: &ViewContext<Self>) -> View {
        let sender = context.sender();
        Border::new()
            .on_preview_key_down(RoutedCallback::new(move |tecla: KeyEventInfo| {
                let mensagem = match tecla.key {
                    VirtualKey::ENTER => Mensagem::AbrirPrimeiro,
                    VirtualKey::ESCAPE => Mensagem::LimparFiltro,
                    _ => return false,
                };
                if !tecla.status.was_down {
                    let _ = sender.send(mensagem);
                }
                true
            }))
            .content(
                TextBox::new()
                    .element_ref(&self.campo_busca)
                    .width(360.0)
                    .placeholder_text("Buscar apps, jogos e atalhos")
                    .automation_name("Buscar")
                    .text(&self.filtro)
                    .on_text_changed(
                        context.callback(|texto: Rc<str>| Mensagem::Filtro(texto.to_string())),
                    ),
            )
            .into()
    }

    fn navegacao(&self, context: &ViewContext<Self>) -> View {
        let item = |secao: Secao, icone: Icon| {
            let etiqueta = secao.etiqueta();
            KeyedView::new(
                etiqueta.clone(),
                NavigationViewItem::new()
                    .tag(&etiqueta)
                    .icon(icone)
                    .is_selected(self.secao == secao)
                    .content(secao.titulo()),
            )
        };
        let mut secoes = vec![
            item(Secao::Todos, Symbol::AllApps.into()),
            item(Secao::Favoritos, Symbol::Favorite.into()),
            item(Secao::Recentes, Symbol::Clock.into()),
            item(Secao::Jogos, Icon::font("\u{e7fc}")),
        ];
        secoes.extend(self.categorias.iter().map(|nome| {
            let icone = match Categoria::de_rotulo(nome) {
                Some(categoria) => Icon::font(categoria.glifo()),
                None => Symbol::Tag.into(),
            };
            item(Secao::Categoria(nome.clone()), icone)
        }));
        let compacto = self.largura < LARGURA_COMPACTA;
        NavigationView::new()
            .pane_display_mode(if compacto {
                NavigationViewPaneDisplayMode::LeftCompact
            } else {
                NavigationViewPaneDisplayMode::Left
            })
            .is_pane_open(!compacto)
            .open_pane_length(PAINEL)
            .is_settings_visible(false)
            .is_pane_toggle_button_visible(false)
            .is_back_button_visible(NavigationViewBackButtonVisible::Collapsed)
            .keyed_menu_items(secoes)
            .keyed_footer_menu_items([item(Secao::Ajustes, Symbol::Setting.into())])
            .on_selected_tag_changed(context.callback(|etiqueta: Option<Rc<str>>| {
                Mensagem::Secao(etiqueta.map(|e| e.to_string()))
            }))
            .content(
                Grid::new()
                    .rows([GridLength::Auto, GridLength::Auto, GridLength::STAR])
                    .children((
                        self.cabecalho(context),
                        InfoBar::new()
                            .grid_row(1)
                            .margin(Thickness::new(MARGEM, 0.0, MARGEM, 12.0))
                            .severity(InfoBarSeverity::Warning)
                            .is_open(self.aviso.is_some())
                            .message(self.aviso.as_deref().unwrap_or_default())
                            .on_closed(context.message(Mensagem::FecharAviso)),
                        // A chave dá a cada seção a sua própria posição de rolagem.
                        Grid::new().grid_row(2).keyed_children([KeyedView::new(
                            self.secao.etiqueta(),
                            self.corpo(context),
                        )]),
                    )),
            )
            .into()
    }

    fn cabecalho(&self, context: &ViewContext<Self>) -> View {
        let titulo = TextBlock::new()
            .text(self.secao.titulo())
            .font_size(28.0)
            .font_weight(FontWeight::SEMI_BOLD)
            .text_trimming(TextTrimming::CharacterEllipsis)
            .automation_heading_level(AutomationHeadingLevel::Level1);
        // O botão mostra o modo para o qual ele muda.
        let (glifo, exibir) = match self.usuario.exibicao {
            Exibicao::Grade => ("\u{e8fd}", "Exibir em lista"),
            Exibicao::Lista => ("\u{f0e2}", "Exibir em grade"),
        };
        let acoes = StackPanel::new()
            .grid_column(1)
            .orientation(Orientation::Horizontal)
            .vertical_alignment(VerticalAlignment::Center)
            .spacing(8.0)
            .children((
                ProgressRing::new()
                    .width(16.0)
                    .height(16.0)
                    .is_active(self.varredura.is_some()),
                Button::new()
                    .style(ButtonStyle::Subtle)
                    .automation_name(exibir)
                    .is_enabled(self.secao != Secao::Ajustes)
                    .on_click(context.message(Mensagem::AlternarExibicao))
                    .content(FontIcon::new().glyph(glifo).font_size(16.0))
                    .tooltip(exibir),
                Button::new()
                    .style(ButtonStyle::Subtle)
                    .automation_name("Atualizar a lista")
                    .is_enabled(self.varredura.is_none())
                    .on_click(context.message(Mensagem::Varrer { refazer: false }))
                    .content(FontIcon::new().glyph("\u{e72c}").font_size(16.0))
                    .tooltip("Atualizar a lista"),
                Button::new()
                    .on_click(context.message(Mensagem::Adicionar))
                    .content("Adicionar"),
            ));
        let mut partes: Vec<View> = vec![
            Grid::new()
                .columns([GridLength::STAR, GridLength::Auto])
                .children((titulo, acoes))
                .into(),
        ];
        if self.secao != Secao::Ajustes {
            partes.push(self.barra(context));
        }
        StackPanel::new()
            .spacing(8.0)
            .margin(Thickness::new(MARGEM, 16.0, MARGEM, 12.0))
            .children(partes)
            .into()
    }

    /// Filtros por categoria e origem, classificação e contagem.
    fn barra(&self, context: &ViewContext<Self>) -> View {
        // As três caixas dividem a linha com a contagem em janelas estreitas.
        let largura = ((self.disponivel() - 88.0) / 3.0).clamp(96.0, 184.0);
        let mut partes = Vec::new();
        // Dentro de uma categoria o filtro teria uma opção só.
        if !matches!(self.secao, Secao::Categoria(_)) {
            let categorias = self.categorias_da_secao.clone();
            let rotulos =
                std::iter::once("Todas as categorias").chain(categorias.iter().map(String::as_str));
            let selecionada = self
                .categoria
                .as_ref()
                .and_then(|nome| categorias.iter().position(|outra| outra == nome))
                .map_or(0, |i| i + 1);
            // A chave recria a caixa quando as opções mudam; senão, ela perderia a seleção.
            let chave = format!("categoria:{categorias:?}");
            let caixa = ComboBox::new()
                .width(largura)
                .automation_name("Filtrar por categoria")
                .items_source(rotulos)
                .selected_index(selecionada);
            partes.push(KeyedView::new(
                chave,
                caixa.on_selection_changed(context.callback(move |indice: Option<usize>| {
                    match indice {
                        Some(0) => Mensagem::Categoria(None),
                        Some(i) => Mensagem::Categoria(categorias.get(i - 1).cloned()),
                        None => Mensagem::Nada,
                    }
                })),
            ));
        }
        let origens = self.origens.clone();
        let rotulos =
            std::iter::once("Todas as origens").chain(origens.iter().map(|origem| origem.rotulo()));
        let selecionada = self
            .origem
            .and_then(|origem| origens.iter().position(|outra| *outra == origem))
            .map_or(0, |i| i + 1);
        let chave = format!("origem:{origens:?}");
        let caixa = ComboBox::new()
            .width(largura)
            .automation_name("Filtrar por origem")
            .items_source(rotulos)
            .selected_index(selecionada);
        partes.push(KeyedView::new(
            chave,
            caixa.on_selection_changed(context.callback(
                move |indice: Option<usize>| match indice {
                    Some(0) => Mensagem::Origem(None),
                    Some(i) => Mensagem::Origem(origens.get(i - 1).copied()),
                    None => Mensagem::Nada,
                },
            )),
        ));
        // Na busca vale a relevância, e "Recentes" já tem a sua ordem.
        if self.secao != Secao::Recentes && self.filtro.trim().is_empty() {
            partes.push(KeyedView::new(
                "ordem",
                ComboBox::new()
                    .width(largura)
                    .automation_name("Classificar por")
                    .items_source(Ordem::TODAS.map(Ordem::rotulo))
                    .selected_index(Ordem::TODAS.iter().position(|o| *o == self.usuario.ordem))
                    .on_selection_changed(context.callback(Mensagem::Ordem)),
            ));
        }
        partes.push(KeyedView::new(
            "total",
            TextBlock::new()
                .text(match self.total {
                    1 => "1 item".to_owned(),
                    n => format!("{n} itens"),
                })
                .opacity(0.7)
                .vertical_alignment(VerticalAlignment::Center),
        ));
        StackPanel::new()
            .orientation(Orientation::Horizontal)
            .spacing(8.0)
            .min_height(32.0)
            .keyed_children(partes)
            .into()
    }

    fn corpo(&self, context: &ViewContext<Self>) -> View {
        if self.secao == Secao::Ajustes {
            return ajustes::ver(
                &self.usuario,
                self.inicia_com_windows,
                self.disponivel(),
                context,
            );
        }
        if self.linhas.is_empty() {
            let texto = if !self.filtro.trim().is_empty() {
                "Nenhum resultado para essa busca."
            } else if self.origem.is_some() || self.categoria.is_some() {
                "Nenhum item combina com esses filtros."
            } else if self.varredura.is_some() {
                "Procurando apps e jogos…"
            } else {
                self.secao.vazio()
            };
            return TextBlock::new()
                .text(texto)
                .opacity(0.7)
                .max_width(420.0)
                .text_alignment(TextAlignment::Center)
                .text_wrapping(TextWrapping::Wrap)
                .horizontal_alignment(HorizontalAlignment::Center)
                .vertical_alignment(VerticalAlignment::Center)
                .into();
        }
        let linhas = Rc::clone(&self.linhas);
        let categorias = Rc::clone(&self.opcoes);
        let formato = self.formato();
        let ao_agir = context.callback(Mensagem::Agir);
        let fonte = VirtualSource::new(
            self.revisao,
            linhas.len(),
            |indice| indice,
            move |indice| {
                View::component::<Linha>(Entrada {
                    ladrilhos: Rc::clone(&linhas[indice]),
                    categorias: Rc::clone(&categorias),
                    formato,
                    ao_agir: ao_agir.clone(),
                })
            },
        );
        ScrollViewer::new()
            .content(
                ItemsRepeater::new()
                    .margin(Thickness::new(MARGEM, 0.0, MARGEM, 16.0))
                    .virtual_source(fonte),
            )
            .into()
    }

    fn ver_dialogo(&self, context: &ViewContext<Self>) -> ContentDialog {
        let campo_nome = |nome: &str, rotulo: &str, dica: &str| {
            TextBox::new()
                .header(rotulo)
                .placeholder_text(dica)
                .text(nome)
                .on_text_changed(
                    context.callback(|texto: Rc<str>| Mensagem::CampoNome(texto.to_string())),
                )
        };
        let base = ContentDialog::new()
            .close_button_text("Cancelar")
            .default_button(ContentDialogButton::Primary)
            .is_open(self.dialogo.is_some())
            .on_closed(context.callback(Mensagem::Dialogo));
        match &self.dialogo {
            None => base,
            Some(Dialogo::Adicionar { nome, alvo }) => base
                .title("Adicionar ao FinLauncher")
                .primary_button_text("Adicionar")
                .is_primary_button_enabled(!alvo.trim().is_empty())
                .content(
                    StackPanel::new().width(400.0).spacing(12.0).children((
                        Grid::new()
                            .columns([GridLength::STAR, GridLength::Auto])
                            .column_spacing(8.0)
                            .children((
                                TextBox::new()
                                    .header("Arquivo, pasta ou endereço")
                                    .placeholder_text("C:\\Jogos\\jogo.exe ou https://…")
                                    .text(alvo)
                                    .on_text_changed(context.callback(|texto: Rc<str>| {
                                        Mensagem::CampoAlvo(texto.to_string())
                                    })),
                                Button::new()
                                    .grid_column(1)
                                    .vertical_alignment(VerticalAlignment::Bottom)
                                    .is_enabled(self.seletor.is_none())
                                    .on_click(context.message(Mensagem::Procurar))
                                    .content("Procurar…"),
                            )),
                        campo_nome(nome, "Nome", "Opcional"),
                    )),
                ),
            Some(Dialogo::Categoria { nome, .. }) => base
                .title("Nova categoria")
                .primary_button_text("Criar")
                .is_primary_button_enabled(!nome.trim().is_empty())
                .content(campo_nome(nome, "Nome", "Ex.: Trabalho")),
        }
    }
}

fn e_url(texto: &str) -> bool {
    let texto = texto.trim();
    (texto.starts_with("https://") || texto.starts_with("http://"))
        && !texto.contains(char::is_whitespace)
}

fn preparar_janela(janela: HWND) {
    JANELA.set(janela);
    unsafe {
        let _ = SetWindowSubclass(janela, Some(ao_fechar), 1, 0);
    }
    let icone = LPARAM(residente::icone_do_executavel().0 as isize);
    for tamanho in [ICON_SMALL, ICON_BIG] {
        unsafe {
            SendMessageW(
                janela,
                WM_SETICON,
                Some(WPARAM(tamanho as usize)),
                Some(icone),
            )
        };
    }
}

/// Encerra o processo direto, sem desmontar a interface.
///
/// O WinUI causa uma violação de acesso ao destruir a janela com um diálogo aberto. Como cada
/// mudança é gravada na hora, só falta guardar a posição da janela.
extern "system" fn ao_fechar(
    janela: HWND,
    mensagem: u32,
    w: WPARAM,
    l: LPARAM,
    _: usize,
    _: usize,
) -> LRESULT {
    if mensagem == WM_CLOSE {
        let _ = unsafe { ShowWindow(janela, SW_HIDE) };
        salvar_posicao();
        std::process::exit(0);
    }
    unsafe { DefSubclassProc(janela, mensagem, w, l) }
}
