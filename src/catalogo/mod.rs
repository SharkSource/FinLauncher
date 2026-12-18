//! Modelo de itens e varredura das fontes (Menu Iniciar, Steam, Xbox, Epic, GOG).

mod epic;
mod gog;
mod menu_iniciar;
mod steam;
mod vdf;
mod xbox;

use crate::categoria::{self, Categoria};
use crate::{busca, com, dados, imagens};
use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use std::path::{Component, Path, PathBuf, Prefix};
use std::time::Duration;

#[derive(Clone, Copy, Debug, Deserialize, Eq, Hash, PartialEq, Serialize)]
pub enum Origem {
    Aplicativo,
    Steam,
    Xbox,
    Epic,
    Gog,
    Manual,
}

impl Origem {
    pub const TODAS: [Self; 6] = [
        Self::Aplicativo,
        Self::Steam,
        Self::Xbox,
        Self::Epic,
        Self::Gog,
        Self::Manual,
    ];

    pub fn e_jogo(self) -> bool {
        matches!(self, Self::Steam | Self::Xbox | Self::Epic | Self::Gog)
    }

    pub fn rotulo(self) -> &'static str {
        match self {
            Self::Aplicativo => "Aplicativo",
            Self::Steam => "Steam",
            Self::Xbox => "Xbox",
            Self::Epic => "Epic Games",
            Self::Gog => "GOG",
            Self::Manual => "Atalho",
        }
    }
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
pub struct Item {
    pub id: String,
    pub nome: String,
    pub origem: Origem,
    /// Qualquer coisa que o Shell saiba abrir: caminho, URL ou `shell:AppsFolder\...`.
    pub alvo: String,
    #[serde(default)]
    pub argumentos: String,
    #[serde(default)]
    pub pasta: String,
    /// Miniatura já reduzida, no cache em disco.
    #[serde(default)]
    pub imagem: Option<PathBuf>,
    /// Deduzida na varredura; a escolha do usuário fica em `Usuario::categorias`.
    #[serde(default)]
    pub categoria: Categoria,
    /// A miniatura é uma capa vertical (2:3), e não um ícone quadrado.
    #[serde(default)]
    pub capa: bool,
}

impl Item {
    fn novo(origem: Origem, chave: &str, nome: String, alvo: String) -> Self {
        Self {
            id: format!("{origem:?}:{chave}").to_lowercase(),
            nome,
            origem,
            alvo,
            argumentos: String::new(),
            pasta: String::new(),
            imagem: None,
            categoria: if origem.e_jogo() {
                Categoria::Jogos
            } else {
                Categoria::Outros
            },
            capa: false,
        }
    }

    /// Apps empacotados (com "!" no AUMID) e URLs não abrem como administrador.
    pub fn aceita_administrador(&self) -> bool {
        matches!(self.origem, Origem::Aplicativo | Origem::Manual)
            && !self.alvo.contains('!')
            && !self.alvo.contains("://")
    }

    /// Item criado pelo usuário a partir de um arquivo, pasta ou URL.
    pub fn manual(nome: &str, alvo: &str) -> Option<Self> {
        let alvo = alvo.trim().trim_matches('"');
        if alvo.is_empty() {
            return None;
        }
        let caminho = Path::new(alvo);
        let nome = match nome.trim() {
            "" => caminho
                .file_stem()
                .filter(|_| !alvo.contains("://"))
                .map_or_else(|| alvo.to_owned(), |n| n.to_string_lossy().into_owned()),
            nome => nome.to_owned(),
        };
        let mut item = Self::novo(Origem::Manual, alvo, nome, alvo.to_owned());
        // Atalhos (.lnk) já trazem a própria pasta de trabalho, argumentos e elevação.
        let atalho = caminho
            .extension()
            .is_some_and(|e| e.eq_ignore_ascii_case("lnk"));
        if !atalho
            && caminho.is_file()
            && let Some(pasta) = caminho.parent()
        {
            item.pasta = pasta.to_string_lossy().into_owned();
        }
        Some(item)
    }

    /// Caminho no disco, quando o alvo é um arquivo ou pasta.
    pub fn caminho(&self) -> Option<&Path> {
        let caminho = Path::new(&self.alvo);
        caminho.is_absolute().then_some(caminho)
    }
}

/// Caminho absoluto em uma unidade deste computador.
///
/// Os arquivos das lojas podem ser alterados por outras contas. Só tocar em um `\\servidor\...`
/// plantado ali já enviaria as credenciais do usuário pela rede.
fn e_local(caminho: &Path) -> bool {
    let mut partes = caminho.components();
    matches!(
        partes.next(),
        Some(Component::Prefix(p)) if matches!(p.kind(), Prefix::Disk(_) | Prefix::VerbatimDisk(_))
    ) && partes.next() == Some(Component::RootDir)
}

/// Varre todas as fontes, grava o cache e devolve o catálogo em ordem alfabética.
///
/// `refazer_imagens` descarta as miniaturas existentes.
pub fn varrer(manuais: Vec<Item>, refazer_imagens: bool) -> Vec<Item> {
    // O Shell exige um apartamento STA; uma thread própria não interfere na de quem chama.
    std::thread::spawn(move || {
        let _com = com::Apartamento::novo();
        varrer_na_thread(manuais, refazer_imagens)
    })
    .join()
    .unwrap_or_default()
}

fn varrer_na_thread(manuais: Vec<Item>, refazer_imagens: bool) -> Vec<Item> {
    let mut imagens = imagens::Gerador::novo(dados::pasta_imagens(), refazer_imagens);
    let mut itens = steam::varrer(&mut imagens);
    itens.extend(epic::varrer(&mut imagens));
    itens.extend(gog::varrer(&mut imagens));
    let jogos_xbox = xbox::identidades();
    itens.extend(menu_iniciar::varrer(&mut imagens, &jogos_xbox));
    itens.extend(manuais.into_iter().map(|mut item| {
        if let Some(caminho) = item.caminho() {
            item.imagem = imagens.icone_de_caminho(&item.id, caminho);
        }
        let (destino, argumentos) = menu_iniciar::destino_do_arquivo(&item.alvo);
        item.categoria = categoria::classificar(&item.nome, &item.alvo, &destino, &argumentos);
        item
    }));
    if refazer_imagens {
        imagens.limpar(Duration::from_secs(10 * 60));
    }
    let itens = unificar(itens);
    if let Err(erro) = dados::salvar_catalogo(&itens) {
        eprintln!("não foi possível gravar o catálogo: {erro}");
    }
    itens
}

/// Remove ids repetidos e atalhos do Menu Iniciar que duplicam um jogo já encontrado na loja.
fn unificar(itens: Vec<Item>) -> Vec<Item> {
    let jogos: HashSet<String> = itens
        .iter()
        .filter(|item| item.origem.e_jogo())
        .map(|item| busca::normalizar(&item.nome))
        .collect();
    let mut ids = HashSet::new();
    let mut itens: Vec<Item> = itens
        .into_iter()
        .filter(|item| {
            item.origem != Origem::Aplicativo || !jogos.contains(&busca::normalizar(&item.nome))
        })
        .filter(|item| ids.insert(item.id.clone()))
        .collect();
    itens.sort_by_cached_key(|item| busca::normalizar(&item.nome));
    itens
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn recusa_caminhos_de_rede_e_relativos() {
        for local in [r"C:\Jogos\a.exe", "d:/jogos", r"\\?\C:\x"] {
            assert!(e_local(Path::new(local)), "{local}");
        }
        for outro in [
            r"\\servidor\pasta\a.exe",
            "//servidor/pasta",
            r"\\?\UNC\servidor\pasta",
            r"\\.\pipe\x",
            r"C:a.exe",
            r"\x",
            "x",
            "",
        ] {
            assert!(!e_local(Path::new(outro)), "{outro}");
        }
    }

    #[test]
    fn jogo_da_loja_substitui_o_atalho_do_menu() {
        let jogo = Item::novo(Origem::Steam, "1", "Celeste".into(), "steam://1".into());
        let atalho = Item::novo(Origem::Aplicativo, "x", "CELESTE".into(), "x".into());
        let outro = Item::novo(Origem::Aplicativo, "y", "Ábaco".into(), "y".into());
        let itens = unificar(vec![jogo.clone(), atalho, outro.clone(), jogo.clone()]);
        assert_eq!(itens, vec![outro, jogo]);
    }

    #[test]
    fn atalho_mantem_a_propria_pasta_de_trabalho() {
        let pasta = std::env::temp_dir().join(format!("finlauncher-lnk-{}", std::process::id()));
        std::fs::create_dir_all(&pasta).unwrap();
        let criar = |nome: &str| {
            let arquivo = pasta.join(nome);
            std::fs::write(&arquivo, b"x").unwrap();
            Item::manual("", &arquivo.to_string_lossy()).unwrap()
        };
        let (atalho, programa) = (criar("TV - Segunda tela.LNK"), criar("jogo.exe"));
        std::fs::remove_dir_all(&pasta).unwrap();
        assert_eq!(atalho.nome, "TV - Segunda tela");
        assert_eq!(atalho.pasta, "");
        assert_eq!(Path::new(&programa.pasta), pasta);
    }

    #[test]
    fn item_manual_deduz_o_nome() {
        let nome = |nome, alvo| Item::manual(nome, alvo).unwrap().nome;
        assert_eq!(nome("", r#""C:\Jogos\Doom.exe""#), "Doom");
        assert_eq!(
            nome("", "https://exemplo.com/a.b"),
            "https://exemplo.com/a.b"
        );
        assert_eq!(nome(" Meu ", r"C:\x.exe"), "Meu");
        assert!(Item::manual("x", "  ").is_none());
    }
}
