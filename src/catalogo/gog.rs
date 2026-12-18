use super::{Item, Origem};
use crate::imagens::Gerador;
use std::path::Path;
use windows_registry::LOCAL_MACHINE;

pub fn varrer(imagens: &mut Gerador) -> Vec<Item> {
    // O GOG é de 32 bits: no Windows de 64, o registro dele fica separado.
    let chave = if cfg!(target_pointer_width = "64") {
        r"SOFTWARE\WOW6432Node\GOG.com\Games"
    } else {
        r"SOFTWARE\GOG.com\Games"
    };
    let Ok(raiz) = LOCAL_MACHINE.open(chave) else {
        return Vec::new();
    };
    let Ok(ids) = raiz.keys() else {
        return Vec::new();
    };
    ids.filter_map(|id| {
        let chave = raiz.open(&id).ok()?;
        let valor = |nome: &str| chave.get_string(nome).unwrap_or_default();
        // Expansões e DLCs apontam para o jogo principal.
        if !valor("dependsOn").is_empty() {
            return None;
        }
        let (nome, executavel) = (valor("gameName"), valor("exe"));
        if nome.is_empty() || !Path::new(&executavel).is_file() {
            return None;
        }
        let mut item = Item::novo(Origem::Gog, &id, nome, executavel);
        item.argumentos = valor("launchParam");
        item.pasta = valor("workingDir");
        item.imagem = imagens.icone_de_caminho(&item.id, Path::new(&item.alvo));
        Some(item)
    })
    .collect()
}
