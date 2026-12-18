use super::{Item, Origem, e_local};
use crate::imagens::Gerador;
use serde::Deserialize;
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct Manifesto {
    display_name: String,
    app_name: String,
    #[serde(default)]
    catalog_namespace: String,
    #[serde(default)]
    catalog_item_id: String,
    #[serde(default)]
    install_location: String,
    #[serde(default)]
    launch_executable: String,
    #[serde(default)]
    app_categories: Vec<String>,
    #[serde(default, rename = "bIsIncompleteInstall")]
    incompleto: bool,
}

pub fn varrer(imagens: &mut Gerador) -> Vec<Item> {
    let dados = std::env::var_os("ProgramData").unwrap_or_else(|| r"C:\ProgramData".into());
    let pasta = PathBuf::from(dados).join(r"Epic\EpicGamesLauncher\Data\Manifests");
    let Ok(arquivos) = fs::read_dir(pasta) else {
        return Vec::new();
    };
    arquivos
        .flatten()
        .map(|arquivo| arquivo.path())
        .filter(|caminho| caminho.extension().is_some_and(|e| e == "item"))
        .filter_map(|caminho| ler(&fs::read_to_string(caminho).ok()?))
        .map(|(mut item, executavel)| {
            if e_local(&executavel) {
                item.imagem = imagens.icone_de_caminho(&item.id, &executavel);
            }
            item
        })
        .collect()
}

fn ler(texto: &str) -> Option<(Item, PathBuf)> {
    let m: Manifesto = serde_json::from_str(texto).ok()?;
    let jogo = m.app_categories.is_empty() || m.app_categories.iter().any(|c| c == "games");
    // Os ids compõem uma URL que o Shell executa: nada além de identificadores simples.
    let seguro = |id: &str| {
        id.bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.'))
    };
    if m.incompleto
        || !jogo
        || m.launch_executable.is_empty()
        || m.app_name.is_empty()
        || ![&m.app_name, &m.catalog_namespace, &m.catalog_item_id]
            .into_iter()
            .all(|id| seguro(id))
    {
        return None;
    }
    let app = if m.catalog_namespace.is_empty() || m.catalog_item_id.is_empty() {
        m.app_name.clone()
    } else {
        format!(
            "{}%3A{}%3A{}",
            m.catalog_namespace, m.catalog_item_id, m.app_name
        )
    };
    let item = Item::novo(
        Origem::Epic,
        &m.app_name,
        m.display_name,
        format!("com.epicgames.launcher://apps/{app}?action=launch&silent=true"),
    );
    Some((
        item,
        Path::new(&m.install_location).join(m.launch_executable),
    ))
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn monta_a_url_da_epic() {
        let (item, executavel) = ler(
            r#"{"DisplayName":"Hades","AppName":"Min","CatalogNamespace":"ns","CatalogItemId":"it",
                "InstallLocation":"D:\\Epic\\Hades","LaunchExecutable":"x64/Hades.exe",
                "AppCategories":["public","games"],"bIsIncompleteInstall":false}"#,
        )
        .unwrap();
        assert_eq!(
            item.alvo,
            "com.epicgames.launcher://apps/ns%3Ait%3AMin?action=launch&silent=true"
        );
        assert_eq!(executavel, Path::new(r"D:\Epic\Hades\x64/Hades.exe"));
    }

    #[test]
    fn ignora_incompletos_complementos_e_ids_suspeitos() {
        let base = |extra: &str| {
            ler(&format!(
                r#"{{"DisplayName":"A","LaunchExecutable":"a.exe",{extra}}}"#
            ))
        };
        assert!(base(r#""AppName":"a""#).is_some());
        assert!(base(r#""AppName":"a","bIsIncompleteInstall":true"#).is_none());
        assert!(base(r#""AppName":"a","AppCategories":["addons"]"#).is_none());
        assert!(base(r#""AppName":"a?x=/y""#).is_none());
    }
}
