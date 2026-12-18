use super::vdf::Valor;
use super::{Item, Origem, e_local};
use crate::imagens::Gerador;
use std::fs;
use std::path::{Path, PathBuf};
use windows_registry::CURRENT_USER;

const INSTALADO: u32 = 4;

pub fn varrer(imagens: &mut Gerador) -> Vec<Item> {
    let Some(raiz) = CURRENT_USER
        .open(r"Software\Valve\Steam")
        .and_then(|chave| chave.get_string("SteamPath"))
        .ok()
        .map(PathBuf::from)
    else {
        return Vec::new();
    };
    jogos(&raiz)
        .into_iter()
        .map(|(id, nome)| {
            let mut item = Item::novo(Origem::Steam, &id, nome, format!("steam://rungameid/{id}"));
            if let Some(capa) = capa(&raiz, &id) {
                item.imagem = imagens.capa(&item.id, &capa);
                item.capa = item.imagem.is_some();
            }
            item
        })
        .collect()
}

/// Pares (appid, nome) dos jogos instalados em todas as bibliotecas.
fn jogos(raiz: &Path) -> Vec<(String, String)> {
    let mut jogos = Vec::new();
    for biblioteca in bibliotecas(raiz) {
        let Ok(arquivos) = fs::read_dir(biblioteca.join("steamapps")) else {
            continue;
        };
        for arquivo in arquivos.flatten() {
            let nome = arquivo.file_name();
            let nome = nome.to_string_lossy();
            if nome.starts_with("appmanifest_")
                && nome.ends_with(".acf")
                && let Ok(texto) = fs::read_to_string(arquivo.path())
                && let Some(jogo) = ler_manifesto(&texto)
            {
                jogos.push(jogo);
            }
        }
    }
    jogos
}

fn bibliotecas(raiz: &Path) -> Vec<PathBuf> {
    let mut pastas = vec![raiz.to_path_buf()];
    if let Some(vdf) = fs::read_to_string(raiz.join(r"steamapps\libraryfolders.vdf"))
        .ok()
        .and_then(|texto| Valor::ler(&texto))
        && let Some(lista) = vdf.campo("libraryfolders")
    {
        for (_, pasta) in lista.campos() {
            if let Some(caminho) = pasta.texto("path").map(PathBuf::from)
                && e_local(&caminho)
                && !pastas.iter().any(|outra| mesma_pasta(outra, &caminho))
            {
                pastas.push(caminho);
            }
        }
    }
    pastas
}

/// O registro usa `c:/program files`; o VDF usa `C:\Program Files`.
fn mesma_pasta(a: &Path, b: &Path) -> bool {
    let chave = |p: &Path| p.to_string_lossy().replace('/', "\\").to_lowercase();
    chave(a) == chave(b)
}

fn ler_manifesto(texto: &str) -> Option<(String, String)> {
    let vdf = Valor::ler(texto)?;
    let estado = vdf.campo("AppState")?;
    let id = estado.texto("appid")?;
    let nome = estado.texto("name")?;
    let instalado = estado.texto("StateFlags")?.parse::<u32>().ok()? & INSTALADO != 0;
    let ferramenta = nome.starts_with("Proton ")
        || nome.starts_with("Steam Linux Runtime")
        || nome.starts_with("Steamworks Common");
    // O id vai parar em uma URL que o Shell executa: só dígitos.
    let id_valido = !id.is_empty() && id.bytes().all(|b| b.is_ascii_digit());
    (instalado && !ferramenta && id_valido).then(|| (id.to_owned(), nome.to_owned()))
}

/// A capa fica em `librarycache/<id>/`, às vezes dentro de uma subpasta com nome de hash.
fn capa(raiz: &Path, id: &str) -> Option<PathBuf> {
    const ARQUIVO: &str = "library_600x900.jpg";
    let cache = raiz.join(r"appcache\librarycache");
    let pasta = cache.join(id);
    [pasta.join(ARQUIVO), cache.join(format!("{id}_{ARQUIVO}"))]
        .into_iter()
        .chain(
            fs::read_dir(&pasta)
                .into_iter()
                .flatten()
                .flatten()
                .map(|entrada| entrada.path().join(ARQUIVO)),
        )
        .find(|caminho| caminho.is_file())
}

#[cfg(test)]
mod testes {
    use super::*;

    fn manifesto(id: &str, nome: &str, estado: u32) -> String {
        format!(
            "\"AppState\"\n{{\n\"appid\" \"{id}\"\n\"name\" \"{nome}\"\n\"StateFlags\" \"{estado}\"\n}}"
        )
    }

    #[test]
    fn filtra_o_que_nao_e_jogo_instalado() {
        assert!(ler_manifesto(&manifesto("504230", "Celeste", 4)).is_some());
        assert!(ler_manifesto(&manifesto("504230", "Celeste", 1026)).is_none());
        assert!(ler_manifesto(&manifesto("1", "Proton 9.0", 4)).is_none());
        assert!(ler_manifesto(&manifesto("1&x", "Estranho", 4)).is_none());
    }

    #[test]
    fn percorre_todas_as_bibliotecas_e_acha_a_capa() {
        let base = std::env::temp_dir().join(format!("finlauncher-steam-{}", std::process::id()));
        let (raiz, outra) = (base.join("Steam"), base.join("Outra"));
        let capas = raiz.join(r"appcache\librarycache\20\abc123");
        for pasta in [
            raiz.join("steamapps"),
            outra.join("steamapps"),
            capas.clone(),
        ] {
            fs::create_dir_all(pasta).unwrap();
        }
        let escapar = |p: &Path| p.to_string_lossy().replace('\\', "\\\\");
        fs::write(
            raiz.join(r"steamapps\libraryfolders.vdf"),
            format!(
                "\"libraryfolders\" {{ \"0\" {{ \"path\" \"{}\" }} \"1\" {{ \"path\" \"{}\" }} }}",
                escapar(&raiz),
                escapar(&outra)
            ),
        )
        .unwrap();
        fs::write(
            raiz.join(r"steamapps\appmanifest_10.acf"),
            manifesto("10", "Um", 4),
        )
        .unwrap();
        fs::write(
            outra.join(r"steamapps\appmanifest_20.acf"),
            manifesto("20", "Dois", 6),
        )
        .unwrap();
        fs::write(capas.join("library_600x900.jpg"), b"x").unwrap();

        let encontrados = jogos(&raiz);
        let achou = capa(&raiz, "20");
        let sem_capa = capa(&raiz, "10");
        fs::remove_dir_all(&base).unwrap();

        assert_eq!(
            encontrados,
            [("10".into(), "Um".into()), ("20".into(), "Dois".into())]
        );
        assert!(achou.is_some());
        assert!(sem_capa.is_none());
    }
}
