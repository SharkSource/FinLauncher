use super::{logotipo, miniatura};
use crate::acoes::{self, Acao};
use crate::arquivos::{self, Achado};
use crate::catalogo::{self, Item};
use crate::dados::{self, Usuario};
use crate::{abrir, busca, comando, conta, imagens, transferencia, web};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::{Arc, Mutex};
use std::time::Duration;
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
use windows::Win32::Graphics::Dwm::{
    DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_ROUND, DwmSetWindowAttribute,
};
use windows::Win32::Graphics::Gdi::{
    GetMonitorInfoW, MONITOR_DEFAULTTONEAREST, MONITORINFO, MonitorFromPoint,
};
use windows::Win32::System::Threading::GetCurrentThreadId;
use windows::Win32::UI::HiDpi::{GetDpiForMonitor, MDT_EFFECTIVE_DPI};
use windows::Win32::UI::Shell::{DefSubclassProc, SetWindowSubclass};
use windows::Win32::UI::WindowsAndMessaging::{
    GWL_EXSTYLE, GWL_STYLE, GetClientRect, GetCursorPos, GetWindowLongW, GetWindowThreadProcessId,
    PostMessageW, SWP_FRAMECHANGED, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOZORDER, SetForegroundWindow,
    SetWindowLongW, SetWindowPos, WA_INACTIVE, WM_ACTIVATE, WM_CLOSE, WS_CAPTION, WS_EX_TOOLWINDOW,
    WS_MAXIMIZEBOX, WS_MINIMIZEBOX, WS_SYSMENU, WS_THICKFRAME,
};
use windows_reactor::*;

const LARGURA: f64 = 640.0;
const ALTURA_CAMPO: f64 = 64.0;
const ALTURA_RESULTADO: f64 = 52.0;
/// Sob um recado; sob os resultados, o rodapé traz as teclas do selecionado.
const RODAPE: f64 = 8.0;
const RODAPE_COM_TECLAS: f64 = 32.0;
const LIMITE: usize = 8;
const LIMITE_DE_ITENS: usize = 7;
/// Favoritos lado a lado, em até duas fileiras.
const COLUNAS: usize = 6;
const LIMITE_DE_FAVORITOS: usize = 2 * COLUNAS;
const LADO_DO_FAVORITO: f64 = 104.0;
/// A partir daqui o nome pode não caber em duas linhas, e uma dica o mostra inteiro.
const NOME_LONGO: usize = 20;
/// Linhas garantidas aos arquivos, quando há.
const VAGAS_DE_ARQUIVOS: usize = 4;
const VALIDADE_DO_CATALOGO: Duration = Duration::from_secs(10 * 60);

pub fn executar() {
    if let Err(erro) = App::run_component::<BuscaRapida>(posicao()) {
        eprintln!("a busca rápida terminou com erro: {erro}");
    }
}

#[derive(Clone)]
enum Mensagem {
    Nada,
    Texto(String),
    Mover(isize),
    /// De uma fileira de favoritos para a outra.
    TrocarFileira,
    Confirmar {
        alternativa: bool,
    },
    Escolher(usize),
    /// O resultado vai inteiro, e não a posição: a lista pode mudar com o menu aberto.
    Menu(Escolhido, Opcao),
    /// Posição do favorito, com Ctrl + número.
    AbrirFavorito(usize),
    Fechar,
    Varrido(Vec<Item>),
    /// As listas de arquivos e, se ainda há discos sendo listados, por onde esperar o próximo.
    Listados(Arc<Vec<String>>, Option<Arc<Mutex<arquivos::Andamento>>>),
    Icones(Vec<(String, Option<PathBuf>)>),
}

#[derive(Clone, PartialEq)]
enum Resultado {
    Comando(String),
    Web(String),
    Conta(f64),
    /// Posição em `itens`.
    Item(usize),
    Acao(Acao),
    Arquivo(Achado),
}

/// O que o menu de um resultado oferece.
#[derive(Clone, Copy)]
enum Opcao {
    Abrir,
    Administrador,
    MostrarNoExplorador,
    AlternarFavorito,
    MoverFavorito { adiante: bool },
}

/// O que identifica um resultado quando a lista é refeita.
#[derive(Clone, PartialEq)]
enum Escolhido {
    Item(String),
    Outro(Resultado),
}

struct BuscaRapida {
    itens: Vec<Item>,
    chaves: Vec<String>,
    usuario: Usuario,
    texto: String,
    resultados: Vec<Resultado>,
    selecionado: usize,
    /// O próximo Enter executa esta ação.
    confirmando: Option<Acao>,
    /// `None` até a primeira busca que precise delas.
    listas: Option<Arc<Vec<String>>>,
    listando: bool,
    /// Miniaturas dos tipos de arquivo já vistos; `None` enquanto não chegam.
    icones: HashMap<String, Option<PathBuf>>,
    erro: Option<String>,
    varredura: Option<ComponentTask>,
    campo: ElementRef<TextBox>,
}

impl Component for BuscaRapida {
    type Input = Option<ScreenPoint>;
    type Message = Mensagem;

    fn create(_: &Self::Input, context: &ComponentContext<Self>) -> Self {
        let usuario = dados::usuario();
        // Dentro da validade, nem toca nas fontes: a janela abre, lê o cache e pronto.
        let varredura = dados::idade_do_catalogo()
            .is_none_or(|idade| idade > VALIDADE_DO_CATALOGO)
            .then(|| {
                let manuais = usuario.manuais.clone();
                context
                    .spawn_background(move |_| Mensagem::Varrido(catalogo::varrer(manuais, false)))
            });
        let _ = context.run_window(|janela| {
            preparar_janela(HWND(janela.as_raw()));
            Mensagem::Nada
        });
        let mut busca = Self {
            itens: Vec::new(),
            chaves: Vec::new(),
            usuario,
            texto: String::new(),
            resultados: Vec::new(),
            selecionado: 0,
            confirmando: None,
            listas: None,
            listando: false,
            icones: HashMap::new(),
            erro: None,
            varredura,
            campo: ElementRef::new(),
        };
        busca.receber(dados::catalogo(), 0);
        busca
    }

    fn update(&mut self, mensagem: Mensagem, context: &ComponentContext<Self>) {
        match mensagem {
            Mensagem::Nada => {}
            Mensagem::Texto(texto) => {
                if texto != self.texto {
                    self.texto = texto;
                    self.procurar(0);
                    self.pedir_listas(context);
                    self.pedir_icones(context);
                }
            }
            Mensagem::Mover(passo) => {
                self.confirmando = None;
                let total = self.resultados.len() as isize;
                if total > 0 {
                    self.selecionado =
                        (self.selecionado as isize + passo).rem_euclid(total) as usize;
                }
            }
            Mensagem::TrocarFileira => {
                self.selecionado = outra_fileira(self.selecionado, self.resultados.len());
            }
            Mensagem::Confirmar { alternativa } => {
                self.abrir(self.selecionado, alternativa, context);
            }
            Mensagem::Escolher(indice) => self.abrir(indice, false, context),
            Mensagem::AbrirFavorito(indice) => {
                if self.mostra_favoritos() {
                    self.abrir(indice, false, context);
                }
            }
            Mensagem::Menu(alvo, opcao) => {
                let alvo = Some(alvo);
                let posicao = (0..self.resultados.len()).find(|&i| self.escolhido(i) == alvo);
                if let Some(posicao) = posicao {
                    self.atender(posicao, opcao, context);
                }
            }
            Mensagem::Fechar => {
                let _ = context.close_window();
            }
            Mensagem::Varrido(itens) => {
                self.varredura = None;
                if itens != self.itens {
                    self.manter_escolha(|busca, minimo| busca.receber(itens, minimo));
                    self.pedir_icones(context);
                }
            }
            Mensagem::Listados(listas, andamento) => {
                self.listas = Some(listas);
                self.listando = andamento.is_some();
                self.manter_escolha(Self::procurar);
                self.pedir_icones(context);
                if let Some(andamento) = andamento {
                    context.spawn_background(move |_| {
                        let ha_mais = andamento.lock().is_ok_and(|mut a| a.esperar());
                        Mensagem::Listados(
                            Arc::new(arquivos::carregar()),
                            ha_mais.then_some(andamento),
                        )
                    });
                }
            }
            Mensagem::Icones(icones) => self.icones.extend(icones),
        }
    }

    fn view(&self, posicao: &Self::Input, context: &mut ViewContext<Self>) -> View {
        let recado = self.recado();
        let em_grade = recado.is_none() && self.sem_texto();
        let total = self.resultados.len();
        let conteudo = match recado {
            Some(_) => ALTURA_RESULTADO,
            None if em_grade => total.div_ceil(COLUNAS) as f64 * LADO_DO_FAVORITO,
            None => total as f64 * ALTURA_RESULTADO,
        };
        let mut altura = ALTURA_CAMPO;
        let teclas = self.teclas();
        if conteudo > 0.0 {
            altura += conteudo;
            altura += match teclas {
                Some(_) => RODAPE_COM_TECLAS,
                None => RODAPE,
            };
        }
        let mut aparencia = WindowVisuals::new()
            .backdrop(SystemBackdrop::Acrylic)
            .client_size(LARGURA, altura)
            .always_on_top(true)
            .minimizable(false)
            .maximizable(false);
        if let Some(posicao) = posicao {
            aparencia = aparencia.initial_position(*posicao);
        }
        context.window_title("Busca rápida do FinLauncher");
        context.window_visuals(aparencia);
        let campo = self.campo.clone();
        context.use_effect("foco", (), move || {
            let _ = campo.request_focus();
            None
        });

        let context = &*context;
        let mut lista: Vec<View> = match recado {
            Some(recado) => vec![
                TextBlock::new()
                    .text(recado)
                    .opacity(0.7)
                    .margin(Thickness::xy(20.0, 12.0))
                    .into(),
            ],
            None if em_grade => self
                .resultados
                .chunks(COLUNAS)
                .enumerate()
                .map(|(i, fileira)| self.fileira(i * COLUNAS, fileira, context))
                .collect(),
            None => self
                .resultados
                .iter()
                .enumerate()
                .map(|(i, resultado)| self.linha(i, resultado, context))
                .collect(),
        };
        if let Some(teclas) = teclas {
            lista.push(
                Border::new()
                    .height(RODAPE_COM_TECLAS)
                    .content(
                        TextBlock::new()
                            .text(teclas)
                            .font_size(12.0)
                            .opacity(0.6)
                            .margin(Thickness::xy(20.0, 0.0))
                            .vertical_alignment(VerticalAlignment::Center)
                            .text_trimming(TextTrimming::CharacterEllipsis),
                    )
                    .into(),
            );
        }
        let mostra_favoritos = self.mostra_favoritos();
        let sender = context.sender();
        Border::new()
            .on_preview_key_down(RoutedCallback::new(move |tecla: KeyEventInfo| {
                // Só Ctrl: com AltGr, os números são caracteres.
                if mostra_favoritos
                    && tecla.modifiers == InputModifiers::CONTROL
                    && let Some(posicao) = numero(tecla.key)
                {
                    if !tecla.status.was_down {
                        let _ = sender.send(Mensagem::AbrirFavorito(posicao));
                    }
                    return true;
                }
                let mensagem = match tecla.key {
                    // Sem texto, o campo não precisa das setas laterais.
                    VirtualKey::RIGHT if em_grade => Mensagem::Mover(1),
                    VirtualKey::LEFT if em_grade => Mensagem::Mover(-1),
                    VirtualKey::DOWN | VirtualKey::UP if em_grade && total > COLUNAS => {
                        Mensagem::TrocarFileira
                    }
                    VirtualKey::DOWN => Mensagem::Mover(1),
                    VirtualKey::UP => Mensagem::Mover(-1),
                    VirtualKey::ESCAPE => Mensagem::Fechar,
                    VirtualKey::ENTER if tecla.status.was_down => return true,
                    VirtualKey::ENTER => Mensagem::Confirmar {
                        alternativa: tecla.modifiers.contains(InputModifiers::CONTROL),
                    },
                    _ => return false,
                };
                let _ = sender.send(mensagem);
                true
            }))
            .content(
                StackPanel::new().children((
                    Grid::new()
                        .columns([GridLength::Pixel(32.0), GridLength::STAR])
                        .column_spacing(12.0)
                        .height(ALTURA_CAMPO)
                        // À esquerda, o mesmo recuo dos ícones da lista.
                        .margin(Thickness::new(20.0, 0.0, 12.0, 0.0))
                        .children((
                            Image::new()
                                .source_data(logotipo())
                                .width(32.0)
                                .height(32.0)
                                .vertical_alignment(VerticalAlignment::Center),
                            TextBox::new()
                                .grid_column(1)
                                .element_ref(&self.campo)
                                .height(40.0)
                                .vertical_alignment(VerticalAlignment::Center)
                                .padding(Thickness::xy(12.0, 9.0))
                                .placeholder_text(
                                    "Buscar ou calcular, / para comandos, ? para o Google",
                                )
                                .automation_name("Busca rápida")
                                .text(&self.texto)
                                .on_text_changed(
                                    context.callback(|texto: Rc<str>| {
                                        Mensagem::Texto(texto.to_string())
                                    }),
                                ),
                        )),
                    StackPanel::new().children(lista),
                )),
            )
            .into()
    }
}

impl BuscaRapida {
    fn receber(&mut self, itens: Vec<Item>, minimo: usize) {
        self.chaves = itens
            .iter()
            .map(|item| busca::normalizar(&item.nome))
            .collect();
        self.itens = itens;
        self.procurar(minimo);
    }

    /// Refaz a busca sem trocar a seleção: quem já estava escolhendo não pode abrir outra coisa
    /// por engano.
    fn manter_escolha(&mut self, refazer: impl FnOnce(&mut Self, usize)) {
        let escolhido = self.escolhido(self.selecionado);
        let confirmando = self.confirmando;
        // Um item selecionado não pode perder o lugar para os arquivos que chegam.
        let minimo = match escolhido {
            Some(Escolhido::Item(_)) => self.resultados[..=self.selecionado]
                .iter()
                .filter(|resultado| matches!(resultado, Resultado::Item(_)))
                .count(),
            _ => 0,
        };
        refazer(self, minimo);
        let posicao =
            (0..self.resultados.len()).find(|&posicao| self.escolhido(posicao) == escolhido);
        self.selecionado = posicao.unwrap_or(0);
        self.confirmando = posicao.and(confirmando);
    }

    fn escolhido(&self, posicao: usize) -> Option<Escolhido> {
        Some(match self.resultados.get(posicao)? {
            // As posições mudam quando o catálogo é refeito.
            Resultado::Item(indice) => Escolhido::Item(self.itens[*indice].id.clone()),
            outro => Escolhido::Outro(outro.clone()),
        })
    }

    /// Só na primeira busca com texto: quem abre um favorito não faz o disco trabalhar.
    fn pedir_listas(&mut self, context: &ComponentContext<Self>) {
        let curto = self.texto.trim().chars().count() < arquivos::MINIMO_DE_LETRAS;
        let pedido = self.listas.is_some() || self.listando;
        if pedido || curto || comando_ou_web(&self.texto).is_some() {
            return;
        }
        self.listando = true;
        context.spawn_background(|_| {
            let listas = Arc::new(arquivos::carregar());
            let andamento = arquivos::atualizar().map(|a| Arc::new(Mutex::new(a)));
            Mensagem::Listados(listas, andamento)
        });
    }

    /// Só dos arquivos na tela, e fora da thread da interface: o Shell pode demorar.
    fn pedir_icones(&mut self, context: &ComponentContext<Self>) {
        let mut pedidos = Vec::new();
        for resultado in &self.resultados {
            if let Resultado::Arquivo(arquivo) = resultado {
                let (chave, exemplo) = icone(arquivo);
                if !self.icones.contains_key(&chave) {
                    self.icones.insert(chave.clone(), None);
                    pedidos.push((chave, exemplo));
                }
            }
        }
        if !pedidos.is_empty() {
            context.spawn_background(|_| Mensagem::Icones(imagens::icones_de_arquivos(pedidos)));
        }
    }

    /// `minimo` é quantos itens ficam na lista mesmo que os arquivos precisem do espaço.
    fn procurar(&mut self, minimo: usize) {
        self.selecionado = 0;
        self.confirmando = None;
        self.erro = None;
        self.resultados = match comando_ou_web(&self.texto) {
            Some(resultado) => resultado.into_iter().collect(),
            None => self.combinar(minimo),
        };
    }

    /// Sem texto, a lista são os favoritos ou, na falta deles, os mais usados.
    fn sem_texto(&self) -> bool {
        self.texto.trim().is_empty()
    }

    fn itens_que_combinam(&self, limite: usize) -> Vec<usize> {
        let candidatos = self
            .itens
            .iter()
            .zip(&self.chaves)
            .enumerate()
            .map(|(i, (item, chave))| (i, item, chave.as_str()));
        busca::buscar(&self.texto, candidatos, &self.usuario, limite)
    }

    fn combinar(&self, minimo: usize) -> Vec<Resultado> {
        if self.sem_texto() {
            let mut itens = self.itens_que_combinam(LIMITE_DE_FAVORITOS);
            if itens.is_empty() {
                itens = busca::mais_usados(&self.itens, &self.usuario, COLUNAS);
            }
            return itens.into_iter().map(Resultado::Item).collect();
        }
        let mut resultados: Vec<_> = conta::calcular(&self.texto)
            .map(Resultado::Conta)
            .into_iter()
            .collect();
        let acoes: Vec<_> = acoes::buscar(&busca::normalizar(self.texto.trim())).collect();
        let mut arquivos = match &self.listas {
            Some(listas) => {
                arquivos::buscar(&self.texto, listas, &self.usuario.usos_de_arquivos, LIMITE)
            }
            None => Vec::new(),
        };
        // Um filtro de tipo só faz sentido para arquivos.
        let mut itens = if arquivos::tem_filtro(&self.texto) {
            Vec::new()
        } else {
            self.itens_que_combinam(LIMITE_DE_ITENS)
        };

        let livres = LIMITE.saturating_sub(resultados.len() + acoes.len());
        let garantidas = arquivos.len().min(VAGAS_DE_ARQUIVOS);
        itens.truncate(livres.saturating_sub(garantidas).max(minimo));
        arquivos.truncate(livres.saturating_sub(itens.len()));
        resultados.extend(itens.into_iter().map(Resultado::Item));
        resultados.extend(acoes.into_iter().map(Resultado::Acao));
        resultados.extend(arquivos.into_iter().map(Resultado::Arquivo));
        resultados
    }

    /// Texto que substitui a lista de resultados, quando há algo a dizer.
    fn recado(&self) -> Option<&str> {
        if self.erro.is_some() {
            self.erro.as_deref()
        } else if !self.resultados.is_empty() || comando_ou_web(&self.texto).is_some() {
            None
        } else if self.varredura.is_some() {
            Some("Procurando apps e jogos…")
        } else if self.sem_texto() {
            Some("Digite para buscar. O botão direito em um item o adiciona aos favoritos")
        } else if self.listando {
            Some("Procurando arquivos…")
        } else {
            Some("Nenhum resultado. Comece com / para um comando ou com ? para pesquisar no Google")
        }
    }

    fn mostra_favoritos(&self) -> bool {
        self.sem_texto()
            && self.resultados.first().is_some_and(|primeiro| {
                matches!(primeiro, Resultado::Item(i) if self.e_favorito(&self.itens[*i]))
            })
    }

    fn e_favorito(&self, item: &Item) -> bool {
        self.usuario.favoritos.contains(&item.id)
    }

    /// O que as teclas fazem com o resultado selecionado.
    fn teclas(&self) -> Option<&'static str> {
        if self.recado().is_some() {
            return None;
        }
        Some(match self.resultados.get(self.selecionado)? {
            Resultado::Comando(_) => "Enter executa  ·  Ctrl + Enter como administrador",
            Resultado::Web(_) => "Enter abre no navegador",
            Resultado::Conta(_) => "Enter copia o resultado",
            Resultado::Item(indice) => {
                let administrador = self.itens[*indice].aceita_administrador();
                match (self.sem_texto(), self.mostra_favoritos(), administrador) {
                    (true, false, _) => {
                        "Mais usados  ·  Enter abre  ·  Botão direito adiciona aos favoritos"
                    }
                    (true, true, true) => {
                        "Enter abre  ·  Ctrl + Enter como administrador  ·  Ctrl + número abre direto"
                    }
                    (true, true, false) => "Enter abre  ·  Ctrl + número abre direto",
                    (false, _, true) => "Enter abre  ·  Ctrl + Enter como administrador",
                    (false, _, false) => "Enter abre",
                }
            }
            Resultado::Acao(acao) if self.confirmando == Some(*acao) => {
                "Enter confirma  ·  Esc cancela"
            }
            Resultado::Acao(_) => "Enter executa",
            Resultado::Arquivo(_) => "Enter abre  ·  Ctrl + Enter mostra no Explorador",
        })
    }

    fn menu(&self, posicao: usize, context: &ViewContext<Self>) -> Option<Menu> {
        let mut opcoes = vec![MenuItem::item("abrir", "Abrir")];
        match self.resultados.get(posicao)? {
            Resultado::Item(indice) => {
                let item = &self.itens[*indice];
                if item.aceita_administrador() {
                    opcoes.push(MenuItem::item("admin", "Executar como administrador"));
                }
                if item.caminho().is_some() {
                    opcoes.push(MenuItem::item("explorador", "Mostrar no Explorador"));
                }
                opcoes.push(MenuItem::separator("s1"));
                let favorito = if self.e_favorito(item) {
                    "Remover dos favoritos"
                } else {
                    "Adicionar aos favoritos"
                };
                opcoes.push(MenuItem::item("favorito", favorito));
                if self.mostra_favoritos() {
                    if posicao > 0 {
                        opcoes.push(MenuItem::item("antes", "Mover para a esquerda"));
                    }
                    if posicao + 1 < self.resultados.len() {
                        opcoes.push(MenuItem::item("depois", "Mover para a direita"));
                    }
                }
            }
            Resultado::Arquivo(_) => {
                opcoes.push(MenuItem::item("explorador", "Mostrar no Explorador"));
            }
            _ => return None,
        }
        let alvo = self.escolhido(posicao)?;
        Some(Menu::new(
            opcoes,
            context.callback(move |chave: Key| {
                let opcao = match chave.as_str().unwrap_or_default() {
                    "admin" => Opcao::Administrador,
                    "explorador" => Opcao::MostrarNoExplorador,
                    "favorito" => Opcao::AlternarFavorito,
                    "antes" => Opcao::MoverFavorito { adiante: false },
                    "depois" => Opcao::MoverFavorito { adiante: true },
                    _ => Opcao::Abrir,
                };
                Mensagem::Menu(alvo.clone(), opcao)
            }),
        ))
    }

    fn atender(&mut self, posicao: usize, opcao: Opcao, context: &ComponentContext<Self>) {
        let item = match self.resultados.get(posicao) {
            Some(Resultado::Item(indice)) => Some(self.itens[*indice].clone()),
            _ => None,
        };
        match (opcao, item) {
            (Opcao::Abrir, _) => self.abrir(posicao, false, context),
            // Em arquivos, o Ctrl + Enter é mostrar no Explorador.
            (Opcao::Administrador, _) | (Opcao::MostrarNoExplorador, None) => {
                self.abrir(posicao, true, context);
            }
            (Opcao::MostrarNoExplorador, Some(item)) => {
                if let Some(caminho) = item.caminho() {
                    match abrir::mostrar_no_explorer(caminho) {
                        Ok(()) => {
                            let _ = context.close_window();
                        }
                        Err(erro) => self.erro = Some(format!("{}: {}", item.nome, erro.message())),
                    }
                }
            }
            (Opcao::AlternarFavorito, Some(item)) => {
                self.usuario = dados::alterar(|usuario| usuario.alternar_favorito(&item.id));
                self.manter_escolha(Self::procurar);
            }
            (Opcao::MoverFavorito { adiante }, Some(item)) => {
                let existe = |id: &str| self.itens.iter().any(|item| item.id == id);
                let usuario =
                    dados::alterar(|usuario| usuario.mover_favorito(&item.id, adiante, existe));
                self.usuario = usuario;
                self.manter_escolha(Self::procurar);
            }
            (Opcao::AlternarFavorito | Opcao::MoverFavorito { .. }, None) => {}
        }
    }

    /// `alternativa` é o Ctrl + Enter: como administrador ou, em arquivos, mostrar no Explorador.
    fn abrir(&mut self, posicao: usize, alternativa: bool, context: &ComponentContext<Self>) {
        let Some(resultado) = self.resultados.get(posicao).cloned() else {
            return;
        };
        let feito = match &resultado {
            Resultado::Comando(comando) => comando::executar(comando, alternativa),
            Resultado::Web(texto) => {
                let endereco = web::endereco(texto);
                abrir::executar(abrir::verbo(false), &endereco, "", "")
            }
            Resultado::Conta(valor) => transferencia::copiar(&conta::formatar(*valor, false)),
            Resultado::Item(indice) => {
                let item = &self.itens[*indice];
                abrir::abrir(item, alternativa).inspect(|()| {
                    dados::alterar(|usuario| usuario.registrar_uso(&item.id));
                })
            }
            Resultado::Acao(acao) => {
                if acao.pede_confirmacao() && self.confirmando != Some(*acao) {
                    self.selecionado = posicao;
                    self.confirmando = Some(*acao);
                    return;
                }
                match acao.executar() {
                    Ok(()) => Ok(()),
                    Err(erro) => {
                        self.erro = Some(erro);
                        return;
                    }
                }
            }
            Resultado::Arquivo(arquivo) => {
                let caminho = arquivo.caminho();
                let resultado = if alternativa {
                    abrir::mostrar_no_explorer(&caminho)
                } else {
                    let alvo = caminho.to_string_lossy();
                    abrir::executar(abrir::verbo(false), &alvo, "", &arquivo.pasta)
                };
                resultado.inspect(|()| {
                    dados::alterar(|usuario| {
                        usuario.registrar_uso_de_arquivo(&caminho.to_string_lossy());
                    });
                })
            }
        };
        match feito {
            Ok(()) => {
                let _ = context.close_window();
            }
            Err(erro) if abrir::foi_cancelado(&erro) => {}
            Err(erro) => {
                let erro = erro.message();
                self.erro = Some(match &resultado {
                    Resultado::Item(indice) => format!("{}: {erro}", self.itens[*indice].nome),
                    Resultado::Arquivo(arquivo) => format!("{}: {erro}", arquivo.nome),
                    _ => erro,
                });
            }
        }
    }

    /// Uma fileira de favoritos; `inicio` é a posição do primeiro.
    fn fileira(&self, inicio: usize, itens: &[Resultado], context: &ViewContext<Self>) -> View {
        let favoritos: Vec<View> = itens
            .iter()
            .enumerate()
            .filter_map(|(coluna, resultado)| match resultado {
                Resultado::Item(indice) => {
                    let item = &self.itens[*indice];
                    Some(self.favorito(inicio + coluna, coluna, item, context))
                }
                _ => None,
            })
            .collect();
        Grid::new()
            .columns([GridLength::STAR; COLUNAS])
            .margin(Thickness::xy(8.0, 0.0))
            .children(favoritos)
            .into()
    }

    fn favorito(
        &self,
        posicao: usize,
        coluna: usize,
        item: &Item,
        context: &ViewContext<Self>,
    ) -> View {
        let conteudo = StackPanel::new().spacing(8.0).children((
            Border::new()
                .width(40.0)
                .height(40.0)
                .corner_radius(if item.capa { 4.0 } else { 0.0 })
                .horizontal_alignment(HorizontalAlignment::Center)
                .content(miniatura(
                    item.imagem.as_deref(),
                    40.0,
                    Stretch::UniformToFill,
                )),
            TextBlock::new()
                .text(&item.nome)
                .font_size(12.0)
                .text_alignment(TextAlignment::Center)
                .text_wrapping(TextWrapping::Wrap)
                .text_trimming(TextTrimming::CharacterEllipsis)
                .max_lines(2),
        ));
        let botao = Button::new()
            .style(ButtonStyle::Subtle)
            .horizontal_alignment(HorizontalAlignment::Stretch)
            .horizontal_content_alignment(HorizontalAlignment::Stretch)
            .vertical_content_alignment(VerticalAlignment::Top)
            .height(LADO_DO_FAVORITO)
            .padding(Thickness::new(4.0, 12.0, 4.0, 0.0))
            .automation_name(&item.nome)
            .on_click(context.message(Mensagem::Escolher(posicao)))
            .content(conteudo);
        let mut camadas: Vec<View> = vec![if item.nome.chars().count() > NOME_LONGO {
            botao.tooltip(&item.nome)
        } else {
            botao.into()
        }];
        if posicao < 9 && self.mostra_favoritos() {
            camadas.push(
                TextBlock::new()
                    .text((posicao + 1).to_string())
                    .font_size(11.0)
                    .opacity(0.5)
                    .margin(Thickness::new(8.0, 4.0, 0.0, 0.0))
                    .horizontal_alignment(HorizontalAlignment::Left)
                    .vertical_alignment(VerticalAlignment::Top)
                    .into(),
            );
        }
        if posicao == self.selecionado {
            camadas.push(
                marca(ThemeBrush::Accent)
                    .width(16.0)
                    .height(3.0)
                    .horizontal_alignment(HorizontalAlignment::Center)
                    .vertical_alignment(VerticalAlignment::Bottom)
                    .into(),
            );
        }
        let borda = Border::new()
            .grid_column(coluna as i32)
            .corner_radius(4.0)
            .background(self.fundo(posicao))
            .content(Grid::new().children(camadas));
        self.com_menu(borda, posicao, context)
    }

    /// O menu fica na borda: em um botão, ele abriria com o clique esquerdo.
    fn com_menu(&self, borda: Border, posicao: usize, context: &ViewContext<Self>) -> View {
        match self.menu(posicao, context) {
            Some(menu) => borda.menu(menu),
            None => borda.into(),
        }
    }

    fn fundo(&self, posicao: usize) -> Brush {
        if posicao != self.selecionado {
            Color::transparent().into()
        } else if self.confirmando.is_some() {
            ThemeBrush::SystemCriticalBackground.into()
        } else {
            Color::argb(40, 128, 128, 128).into()
        }
    }

    fn linha(&self, posicao: usize, resultado: &Resultado, context: &ViewContext<Self>) -> View {
        let simbolo = |glifo: &str| -> View { FontIcon::new().glyph(glifo).font_size(20.0).into() };
        let (imagem, nome, rotulo) = match resultado {
            Resultado::Comando(comando) => {
                (simbolo("\u{e756}"), comando.clone(), "Comando".to_owned())
            }
            Resultado::Web(texto) => (
                simbolo("\u{e774}"),
                texto.clone(),
                "Pesquisar no Google".to_owned(),
            ),
            Resultado::Conta(valor) => (
                simbolo("\u{e8ef}"),
                conta::formatar(*valor, true),
                "Enter copia".to_owned(),
            ),
            Resultado::Item(indice) => {
                let item = &self.itens[*indice];
                let imagem = Border::new()
                    .corner_radius(if item.capa { 4.0 } else { 0.0 })
                    .content(miniatura(
                        item.imagem.as_deref(),
                        32.0,
                        Stretch::UniformToFill,
                    ));
                (
                    imagem.into(),
                    item.nome.clone(),
                    item.origem.rotulo().to_owned(),
                )
            }
            Resultado::Acao(acao) => {
                let confirmando = self.confirmando == Some(*acao);
                let rotulo = if confirmando {
                    "Enter de novo para confirmar"
                } else {
                    "Windows"
                };
                (
                    simbolo(acao.simbolo()),
                    acao.nome().to_owned(),
                    rotulo.to_owned(),
                )
            }
            Resultado::Arquivo(arquivo) => {
                let imagem = match self.icones.get(&icone(arquivo).0) {
                    Some(Some(imagem)) => miniatura(Some(imagem), 32.0, Stretch::Uniform),
                    // Enquanto o ícone não chega, ou se o Windows não o tiver.
                    _ if arquivo.e_pasta => simbolo("\u{e8b7}"),
                    _ => simbolo("\u{e8a5}"),
                };
                (imagem, arquivo.nome.clone(), resumir(&arquivo.pasta))
            }
        };
        let alerta = self.confirmando.is_some() && posicao == self.selecionado;
        let mut rotulo = TextBlock::new()
            .grid_column(2)
            .text(rotulo)
            .font_size(12.0)
            .max_width(260.0)
            .text_trimming(TextTrimming::CharacterEllipsis)
            .opacity(if alerta { 1.0 } else { 0.6 })
            .vertical_alignment(VerticalAlignment::Center);
        if alerta {
            rotulo = rotulo
                .foreground(ThemeBrush::SystemCritical)
                .font_weight(FontWeight::SEMI_BOLD);
        }
        let linha = Grid::new()
            .columns([GridLength::Pixel(32.0), GridLength::STAR, GridLength::Auto])
            .column_spacing(12.0)
            .children((
                Border::new().width(32.0).height(32.0).content(imagem),
                TextBlock::new()
                    .grid_column(1)
                    .text(&nome)
                    .vertical_alignment(VerticalAlignment::Center)
                    .text_trimming(TextTrimming::CharacterEllipsis),
                rotulo,
            ));
        let botao = Button::new()
            .style(ButtonStyle::Subtle)
            .horizontal_alignment(HorizontalAlignment::Stretch)
            .horizontal_content_alignment(HorizontalAlignment::Stretch)
            .height(ALTURA_RESULTADO)
            .padding(Thickness::xy(12.0, 0.0))
            .automation_name(nome)
            .on_click(context.message(Mensagem::Escolher(posicao)))
            .content(linha);
        let mut camadas: Vec<View> = vec![match resultado {
            Resultado::Arquivo(arquivo) if resumir(&arquivo.pasta) != arquivo.pasta => {
                botao.tooltip(arquivo.caminho().to_string_lossy())
            }
            _ => botao.into(),
        }];
        if posicao == self.selecionado {
            camadas.push(
                marca(if alerta {
                    ThemeBrush::SystemCritical
                } else {
                    ThemeBrush::Accent
                })
                .width(3.0)
                .height(16.0)
                .horizontal_alignment(HorizontalAlignment::Left)
                .vertical_alignment(VerticalAlignment::Center)
                .into(),
            );
        }
        let borda = Border::new()
            .margin(Thickness::xy(8.0, 0.0))
            .corner_radius(4.0)
            .background(self.fundo(posicao))
            .content(Grid::new().children(camadas));
        self.com_menu(borda, posicao, context)
    }
}

/// O traço que indica o resultado selecionado.
fn marca(cor: ThemeBrush) -> Border {
    Border::new().corner_radius(1.5).background(cor)
}

/// A posição indicada pelas teclas de 1 a 9, inclusive as do teclado numérico.
fn numero(tecla: VirtualKey) -> Option<usize> {
    match tecla.0 {
        codigo @ (0x31..=0x39 | 0x61..=0x69) => Some((codigo & 0xf) as usize - 1),
        _ => None,
    }
}

/// A mesma coluna na outra fileira ou, se ela for mais curta, o último favorito.
fn outra_fileira(posicao: usize, total: usize) -> usize {
    if posicao >= COLUNAS {
        posicao - COLUNAS
    } else {
        (posicao + COLUNAS).min(total.saturating_sub(1))
    }
}

/// `None` quando é uma busca comum; `Some(None)` quando só o sinal foi digitado.
fn comando_ou_web(texto: &str) -> Option<Option<Resultado>> {
    let (texto, criar): (_, fn(String) -> Resultado) = match comando::extrair(texto) {
        Some(comando) => (comando, Resultado::Comando),
        None => (web::extrair(texto)?, Resultado::Web),
    };
    Some((!texto.is_empty()).then(|| criar(texto.to_owned())))
}

/// A chave da miniatura e um arquivo de onde tirá-la. Só programas e atalhos têm ícone próprio; os
/// demais dividem o do tipo.
fn icone(arquivo: &Achado) -> (String, PathBuf) {
    if arquivo.e_pasta {
        // Pastas como "Documentos" têm ícone próprio, que não serve às outras.
        let comum = std::env::var_os("SystemRoot").unwrap_or_else(|| r"C:\Windows".into());
        return ("pasta".into(), comum.into());
    }
    let caminho = arquivo.caminho();
    let extensao = Path::new(&arquivo.nome)
        .extension()
        .map(|extensao| extensao.to_string_lossy().to_lowercase())
        .unwrap_or_default();
    let chave = match extensao.as_str() {
        "exe" | "lnk" | "ico" | "url" | "scr" => format!("arquivo:{}", caminho.display()),
        _ => format!("tipo:{extensao}"),
    };
    (chave, caminho)
}

/// O fim do caminho, que é o que distingue pastas parecidas.
fn resumir(pasta: &str) -> String {
    const MAXIMO: usize = 36;
    let mut inicio = 0;
    while pasta[inicio..].chars().count() > MAXIMO {
        match pasta[inicio + 1..].find('\\') {
            Some(proxima) => inicio += 1 + proxima,
            None => break,
        }
    }
    if inicio == 0 {
        pasta.to_owned()
    } else {
        format!("…{}", &pasta[inicio..])
    }
}

/// Centralizada no terço superior do monitor onde está o cursor.
fn posicao() -> Option<ScreenPoint> {
    unsafe {
        let mut cursor = POINT::default();
        GetCursorPos(&mut cursor).ok()?;
        let monitor = MonitorFromPoint(cursor, MONITOR_DEFAULTTONEAREST);
        let mut info = MONITORINFO {
            cbSize: size_of::<MONITORINFO>() as u32,
            ..Default::default()
        };
        GetMonitorInfoW(monitor, &mut info).ok().ok()?;
        let (mut dpi, mut dpi_vertical) = (96, 96);
        let _ = GetDpiForMonitor(monitor, MDT_EFFECTIVE_DPI, &mut dpi, &mut dpi_vertical);
        let largura = (LARGURA * f64::from(dpi) / 96.0) as i32;
        let area = info.rcWork;
        Some(ScreenPoint::new(
            area.left + (area.right - area.left - largura) / 2,
            area.top + (area.bottom - area.top) / 4,
        ))
    }
}

/// Remove a moldura e o botão da barra de tarefas, e fecha a janela quando ela perde o foco.
fn preparar_janela(janela: HWND) {
    unsafe {
        let mut area = RECT::default();
        let _ = GetClientRect(janela, &mut area);
        let moldura =
            (WS_CAPTION | WS_THICKFRAME | WS_SYSMENU | WS_MINIMIZEBOX | WS_MAXIMIZEBOX).0 as i32;
        let estilo = GetWindowLongW(janela, GWL_STYLE) & !moldura;
        SetWindowLongW(janela, GWL_STYLE, estilo);
        let estendido = GetWindowLongW(janela, GWL_EXSTYLE) | WS_EX_TOOLWINDOW.0 as i32;
        SetWindowLongW(janela, GWL_EXSTYLE, estendido);
        let _ = SetWindowPos(
            janela,
            None,
            0,
            0,
            area.right,
            area.bottom,
            SWP_FRAMECHANGED | SWP_NOMOVE | SWP_NOZORDER | SWP_NOACTIVATE,
        );
        let cantos = DWMWCP_ROUND;
        let _ = DwmSetWindowAttribute(
            janela,
            DWMWA_WINDOW_CORNER_PREFERENCE,
            (&raw const cantos).cast(),
            size_of_val(&cantos) as u32,
        );
        let _ = SetForegroundWindow(janela);
        let _ = SetWindowSubclass(janela, Some(ao_perder_foco), 1, 0);
    }
}

extern "system" fn ao_perder_foco(
    janela: HWND,
    mensagem: u32,
    w: WPARAM,
    l: LPARAM,
    _: usize,
    _: usize,
) -> LRESULT {
    unsafe {
        // O menu de um resultado é outra janela desta mesma thread, e não uma saída da busca.
        let saiu = || GetWindowThreadProcessId(HWND(l.0 as _), None) != GetCurrentThreadId();
        if mensagem == WM_ACTIVATE && (w.0 & 0xffff) as u32 == WA_INACTIVE && saiu() {
            let _ = PostMessageW(Some(janela), WM_CLOSE, WPARAM(0), LPARAM(0));
        }
        DefSubclassProc(janela, mensagem, w, l)
    }
}

#[cfg(test)]
mod testes {
    use super::{numero, outra_fileira, resumir};
    use windows_reactor::VirtualKey;

    #[test]
    fn numeros_indicam_o_favorito() {
        assert_eq!(numero(VirtualKey(0x31)), Some(0));
        assert_eq!(numero(VirtualKey(0x69)), Some(8));
        assert_eq!(numero(VirtualKey(0x30)), None);
        assert_eq!(numero(VirtualKey::ENTER), None);
    }

    #[test]
    fn as_setas_trocam_de_fileira() {
        assert_eq!(outra_fileira(1, 9), 7);
        assert_eq!(outra_fileira(7, 9), 1);
        assert_eq!(outra_fileira(5, 8), 7);
    }

    #[test]
    fn resume_pelo_fim_do_caminho() {
        assert_eq!(resumir(r"D:\DEV"), r"D:\DEV");
        assert_eq!(
            resumir(r"C:\Users\Alguém\Documentos\Trabalho\Relatórios\2026"),
            r"…\Documentos\Trabalho\Relatórios\2026"
        );
        let longo = "a".repeat(60);
        assert_eq!(resumir(&longo), longo);
        assert_eq!(resumir(&format!(r"C:\{longo}")), format!(r"…\{longo}"));
    }
}
