use super::{logotipo, miniatura};
use crate::catalogo::{self, Item};
use crate::dados::{self, Usuario};
use crate::{abrir, arquivos, busca, comando};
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
use windows::Win32::UI::HiDpi::{GetDpiForMonitor, MDT_EFFECTIVE_DPI};
use windows::Win32::UI::Shell::{DefSubclassProc, SetWindowSubclass};
use windows::Win32::UI::WindowsAndMessaging::{
    GWL_EXSTYLE, GWL_STYLE, GetClientRect, GetCursorPos, GetWindowLongW, PostMessageW,
    SWP_FRAMECHANGED, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOZORDER, SetForegroundWindow,
    SetWindowLongW, SetWindowPos, WA_INACTIVE, WM_ACTIVATE, WM_CLOSE, WS_CAPTION, WS_EX_TOOLWINDOW,
    WS_MAXIMIZEBOX, WS_MINIMIZEBOX, WS_SYSMENU, WS_THICKFRAME,
};
use windows_reactor::*;

const LARGURA: f64 = 640.0;
const ALTURA_CAMPO: f64 = 64.0;
const ALTURA_RESULTADO: f64 = 52.0;
const RODAPE: f64 = 8.0;
const LIMITE: usize = 7;
/// Linhas quando há arquivos entre os resultados, e quantas ficam garantidas para eles.
const LIMITE_COM_ARQUIVOS: usize = 8;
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
    Confirmar {
        administrador: bool,
    },
    Escolher(usize),
    Fechar,
    Varrido(Vec<Item>),
    /// As listas de arquivos e, se ainda há discos sendo listados, por onde esperar o próximo.
    Listados(Arc<Vec<String>>, Option<Arc<Mutex<arquivos::Andamento>>>),
}

#[derive(PartialEq)]
enum Escolhido {
    Item(String),
    Arquivo(arquivos::Achado),
}

struct BuscaRapida {
    itens: Vec<Item>,
    chaves: Vec<String>,
    usuario: Usuario,
    texto: String,
    /// O texto começa com `/`: em vez de buscar, executa.
    comando: Option<String>,
    achados: Vec<usize>,
    /// Vêm depois de `achados` na lista, e a seleção percorre os dois.
    arquivos: Vec<arquivos::Achado>,
    /// `None` até a primeira busca que precise delas.
    listas: Option<Arc<Vec<String>>>,
    listando: bool,
    selecionado: usize,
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
            comando: None,
            achados: Vec::new(),
            arquivos: Vec::new(),
            listas: None,
            listando: false,
            selecionado: 0,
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
                }
            }
            Mensagem::Mover(passo) => {
                let total = (self.achados.len() + self.arquivos.len()) as isize;
                if total > 0 {
                    self.selecionado =
                        (self.selecionado as isize + passo).rem_euclid(total) as usize;
                }
            }
            Mensagem::Confirmar { administrador } => {
                self.abrir(self.selecionado, administrador, context);
            }
            Mensagem::Escolher(indice) => self.abrir(indice, false, context),
            Mensagem::Fechar => {
                let _ = context.close_window();
            }
            Mensagem::Varrido(itens) => {
                self.varredura = None;
                if itens != self.itens {
                    self.manter_escolha(|busca, minimo| busca.receber(itens, minimo));
                }
            }
            Mensagem::Listados(listas, andamento) => {
                self.listas = Some(listas);
                self.listando = andamento.is_some();
                self.manter_escolha(Self::procurar);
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
        }
    }

    fn view(&self, posicao: &Self::Input, context: &mut ViewContext<Self>) -> View {
        let recado = self.recado();
        let linhas = match recado {
            Some(_) => 1,
            None => {
                self.achados.len()
                    + self.arquivos.len()
                    + usize::from(self.comando_pronto().is_some())
            }
        };
        let mut altura = ALTURA_CAMPO;
        if linhas > 0 {
            altura += linhas as f64 * ALTURA_RESULTADO + RODAPE;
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
        let lista: Vec<View> = match recado {
            Some(recado) => vec![
                TextBlock::new()
                    .text(recado)
                    .opacity(0.7)
                    .margin(Thickness::xy(20.0, 12.0))
                    .into(),
            ],
            None => match self.comando_pronto() {
                Some(comando) => vec![self.linha(
                    0,
                    FontIcon::new().glyph("\u{e756}").font_size(20.0).into(),
                    comando,
                    "Comando",
                    context,
                )],
                None => self
                    .achados
                    .iter()
                    .enumerate()
                    .map(|(i, &indice)| self.resultado(i, &self.itens[indice], context))
                    .chain(self.arquivos.iter().enumerate().map(|(i, arquivo)| {
                        self.linha(
                            self.achados.len() + i,
                            FontIcon::new()
                                .glyph(simbolo(arquivo))
                                .font_size(20.0)
                                .into(),
                            &arquivo.nome,
                            &resumir(&arquivo.pasta),
                            context,
                        )
                    }))
                    .collect(),
            },
        };
        let sender = context.sender();
        Border::new()
            .on_preview_key_down(RoutedCallback::new(move |tecla: KeyEventInfo| {
                let mensagem = match tecla.key {
                    VirtualKey::DOWN => Mensagem::Mover(1),
                    VirtualKey::UP => Mensagem::Mover(-1),
                    VirtualKey::ESCAPE => Mensagem::Fechar,
                    VirtualKey::ENTER if tecla.status.was_down => return true,
                    VirtualKey::ENTER => Mensagem::Confirmar {
                        administrador: tecla.modifiers.contains(InputModifiers::CONTROL),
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
                                .placeholder_text("Buscar, ou / para executar um comando")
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
        // Um item selecionado não pode perder o lugar para os arquivos que chegam.
        let minimo = match escolhido {
            Some(Escolhido::Item(_)) => self.selecionado + 1,
            _ => 0,
        };
        refazer(self, minimo);
        self.selecionado = (0..self.achados.len() + self.arquivos.len())
            .find(|&posicao| self.escolhido(posicao) == escolhido)
            .unwrap_or(0);
    }

    fn escolhido(&self, posicao: usize) -> Option<Escolhido> {
        match self.achados.get(posicao) {
            Some(&indice) => Some(Escolhido::Item(self.itens[indice].id.clone())),
            None => self
                .arquivos
                .get(posicao - self.achados.len())
                .cloned()
                .map(Escolhido::Arquivo),
        }
    }

    /// Só na primeira busca com texto: quem abre um favorito não faz o disco trabalhar.
    fn pedir_listas(&mut self, context: &ComponentContext<Self>) {
        let curto = self.texto.trim().chars().count() < arquivos::MINIMO_DE_LETRAS;
        if self.listas.is_some() || self.listando || self.comando.is_some() || curto {
            return;
        }
        self.listando = true;
        context.spawn_background(|_| {
            let listas = Arc::new(arquivos::carregar());
            let andamento = arquivos::atualizar().map(|a| Arc::new(Mutex::new(a)));
            Mensagem::Listados(listas, andamento)
        });
    }

    /// O comando digitado, quando já há o que executar.
    fn comando_pronto(&self) -> Option<&str> {
        self.comando
            .as_deref()
            .filter(|comando| !comando.is_empty())
    }

    /// `minimo` é quantos itens ficam na lista mesmo que os arquivos precisem do espaço.
    fn procurar(&mut self, minimo: usize) {
        self.selecionado = 0;
        self.erro = None;
        self.comando = comando::extrair(&self.texto).map(str::to_owned);
        self.arquivos.clear();
        if self.comando.is_some() {
            self.achados.clear();
            return;
        }
        let candidatos = self
            .itens
            .iter()
            .zip(&self.chaves)
            .enumerate()
            .map(|(i, (item, chave))| (i, item, chave.as_str()));
        self.achados = busca::buscar(&self.texto, candidatos, &self.usuario, LIMITE);
        if let Some(listas) = &self.listas {
            self.arquivos = arquivos::buscar(&self.texto, listas, LIMITE_COM_ARQUIVOS);
            let garantidas = self.arquivos.len().min(VAGAS_DE_ARQUIVOS);
            self.achados
                .truncate((LIMITE_COM_ARQUIVOS - garantidas).max(minimo));
            self.arquivos
                .truncate(LIMITE_COM_ARQUIVOS - self.achados.len());
        }
    }

    /// Texto que substitui a lista de resultados, quando há algo a dizer.
    fn recado(&self) -> Option<&str> {
        if self.erro.is_some() {
            self.erro.as_deref()
        } else if self.texto.trim().is_empty()
            || self.comando.is_some()
            || !self.achados.is_empty()
            || !self.arquivos.is_empty()
        {
            None
        } else if self.varredura.is_some() {
            Some("Procurando apps e jogos…")
        } else if self.listando {
            Some("Procurando arquivos…")
        } else {
            Some("Nenhum resultado. Para executar um comando, comece com /")
        }
    }

    fn abrir(&mut self, posicao: usize, administrador: bool, context: &ComponentContext<Self>) {
        if let Some(comando) = self.comando_pronto() {
            match comando::executar(comando, administrador) {
                Ok(()) => {
                    let _ = context.close_window();
                }
                Err(erro) if abrir::foi_cancelado(&erro) => {}
                Err(erro) => self.erro = Some(erro.message()),
            }
            return;
        }
        let Some(&indice) = self.achados.get(posicao) else {
            if let Some(arquivo) = self.arquivos.get(posicao - self.achados.len()) {
                let caminho = arquivo.caminho();
                // "Executar como administrador" não existe para documentos e pastas.
                let resultado = if administrador {
                    abrir::mostrar_no_explorer(&caminho)
                } else {
                    let caminho = caminho.to_string_lossy();
                    abrir::executar(abrir::verbo(false), &caminho, "", &arquivo.pasta)
                };
                match resultado {
                    Ok(()) => {
                        let _ = context.close_window();
                    }
                    Err(erro) if abrir::foi_cancelado(&erro) => {}
                    Err(erro) => self.erro = Some(format!("{}: {}", arquivo.nome, erro.message())),
                }
            }
            return;
        };
        let item = &self.itens[indice];
        match abrir::abrir(item, administrador) {
            Ok(()) => {
                dados::alterar(|usuario| usuario.registrar_uso(&item.id));
                let _ = context.close_window();
            }
            Err(erro) if abrir::foi_cancelado(&erro) => {}
            Err(erro) => self.erro = Some(format!("{}: {}", item.nome, erro.message())),
        }
    }

    fn resultado(&self, posicao: usize, item: &Item, context: &ViewContext<Self>) -> View {
        let imagem = miniatura(item.imagem.as_deref(), 32.0, Stretch::UniformToFill);
        let imagem = Border::new()
            .corner_radius(if item.capa { 4.0 } else { 0.0 })
            .content(imagem);
        self.linha(
            posicao,
            imagem.into(),
            &item.nome,
            item.origem.rotulo(),
            context,
        )
    }

    fn linha(
        &self,
        posicao: usize,
        imagem: View,
        nome: &str,
        rotulo: &str,
        context: &ViewContext<Self>,
    ) -> View {
        let linha = Grid::new()
            .columns([GridLength::Pixel(32.0), GridLength::STAR, GridLength::Auto])
            .column_spacing(12.0)
            .children((
                Border::new().width(32.0).height(32.0).content(imagem),
                TextBlock::new()
                    .grid_column(1)
                    .text(nome)
                    .vertical_alignment(VerticalAlignment::Center)
                    .text_trimming(TextTrimming::CharacterEllipsis),
                TextBlock::new()
                    .grid_column(2)
                    .text(rotulo)
                    .font_size(12.0)
                    .max_width(260.0)
                    .text_trimming(TextTrimming::CharacterEllipsis)
                    .opacity(0.6)
                    .vertical_alignment(VerticalAlignment::Center),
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
        let mut camadas: Vec<View> = vec![botao.into()];
        if posicao == self.selecionado {
            camadas.push(
                Border::new()
                    .width(3.0)
                    .height(16.0)
                    .corner_radius(1.5)
                    .background(ThemeBrush::Accent)
                    .horizontal_alignment(HorizontalAlignment::Left)
                    .vertical_alignment(VerticalAlignment::Center)
                    .into(),
            );
        }
        let fundo = if posicao == self.selecionado {
            Color::argb(40, 128, 128, 128)
        } else {
            Color::transparent()
        };
        Border::new()
            .margin(Thickness::xy(8.0, 0.0))
            .corner_radius(4.0)
            .background(fundo)
            .content(Grid::new().children(camadas))
            .into()
    }
}

fn simbolo(arquivo: &arquivos::Achado) -> &'static str {
    if arquivo.e_pasta {
        return "\u{e8b7}";
    }
    let extensao = arquivo.nome.rsplit_once('.').map_or("", |(_, fim)| fim);
    match extensao.to_lowercase().as_str() {
        "png" | "jpg" | "jpeg" | "gif" | "webp" | "bmp" | "svg" | "ico" | "heic" => "\u{eb9f}",
        "mp3" | "wav" | "flac" | "ogg" | "m4a" | "wma" => "\u{e8d6}",
        "mp4" | "mkv" | "avi" | "mov" | "webm" | "wmv" => "\u{e714}",
        _ => "\u{e8a5}",
    }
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
        if mensagem == WM_ACTIVATE && (w.0 & 0xffff) as u32 == WA_INACTIVE {
            let _ = PostMessageW(Some(janela), WM_CLOSE, WPARAM(0), LPARAM(0));
        }
        DefSubclassProc(janela, mensagem, w, l)
    }
}

#[cfg(test)]
mod testes {
    use super::resumir;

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
