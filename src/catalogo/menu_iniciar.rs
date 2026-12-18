use super::{Item, Origem};
use crate::categoria;
use crate::imagens::Gerador;
use std::collections::HashSet;
use windows::Win32::Foundation::PROPERTYKEY;
use windows::Win32::Storage::EnhancedStorage::{PKEY_Link_Arguments, PKEY_Link_TargetParsingPath};
use windows::Win32::System::Com::{CoTaskMemFree, IBindCtx};
use windows::Win32::UI::Shell::{
    BHID_EnumItems, IEnumShellItems, IShellItem, IShellItem2, SHCreateItemFromParsingName, SIGDN,
    SIGDN_NORMALDISPLAY, SIGDN_PARENTRELATIVEPARSING,
};
use windows::core::{HSTRING, Interface, PWSTR, Result, w};

/// Lista a pasta virtual `AppsFolder`: programas clássicos e apps da Store em um só lugar.
pub fn varrer(imagens: &mut Gerador, jogos_xbox: &HashSet<String>) -> Vec<Item> {
    enumerar()
        .unwrap_or_default()
        .into_iter()
        .filter_map(|shell| {
            let nome = nome(&shell, SIGDN_NORMALDISPLAY)?;
            let aumid = nome_de_analise(&shell)?;
            if irrelevante(&nome, &aumid) {
                return None;
            }
            let origem = if e_jogo_xbox(&aumid, jogos_xbox) {
                Origem::Xbox
            } else {
                Origem::Aplicativo
            };
            let alvo = format!(r"shell:AppsFolder\{aumid}");
            let mut item = Item::novo(origem, &aumid, nome, alvo);
            if !origem.e_jogo() {
                let (destino, argumentos) = destino(&shell);
                item.categoria =
                    categoria::classificar(&item.nome, &item.alvo, &destino, &argumentos);
            }
            item.imagem = imagens.icone(&item.id, || Ok(shell));
            Some(item)
        })
        .collect()
}

fn enumerar() -> Result<Vec<IShellItem>> {
    unsafe {
        let pasta: IShellItem =
            SHCreateItemFromParsingName(w!("shell:AppsFolder"), None::<&IBindCtx>)?;
        let lista: IEnumShellItems = pasta.BindToHandler(None::<&IBindCtx>, &BHID_EnumItems)?;
        let mut itens = Vec::new();
        loop {
            let mut lote = [None];
            let mut lidos = 0;
            if lista.Next(&mut lote, Some(&mut lidos)).is_err() || lidos == 0 {
                return Ok(itens);
            }
            itens.extend(lote.into_iter().flatten());
        }
    }
}

fn nome(item: &IShellItem, tipo: SIGDN) -> Option<String> {
    copiar(unsafe { item.GetDisplayName(tipo) }.ok()?)
}

/// Copia e libera um texto alocado pelo Shell.
fn copiar(texto: PWSTR) -> Option<String> {
    unsafe {
        let copia = texto.to_string().ok();
        CoTaskMemFree(Some(texto.0.cast()));
        copia.filter(|texto| !texto.is_empty())
    }
}

/// Programa e argumentos por trás de um atalho; vazios quando não é um.
fn destino(item: &IShellItem) -> (String, String) {
    let Ok(item) = item.cast::<IShellItem2>() else {
        return Default::default();
    };
    let ler = |chave: &PROPERTYKEY| {
        unsafe { item.GetString(chave) }
            .ok()
            .and_then(copiar)
            .unwrap_or_default()
    };
    (ler(&PKEY_Link_TargetParsingPath), ler(&PKEY_Link_Arguments))
}

pub fn destino_do_arquivo(caminho: &str) -> (String, String) {
    if !caminho.to_lowercase().ends_with(".lnk") {
        return Default::default();
    }
    unsafe { SHCreateItemFromParsingName(&HSTRING::from(caminho), None::<&IBindCtx>) }
        .map(|item: IShellItem| destino(&item))
        .unwrap_or_default()
}

fn nome_de_analise(item: &IShellItem) -> Option<String> {
    nome(item, SIGDN_PARENTRELATIVEPARSING)
}

fn e_jogo_xbox(aumid: &str, jogos: &HashSet<String>) -> bool {
    aumid
        .split_once('_')
        .is_some_and(|(identidade, _)| jogos.contains(identidade))
}

/// Manuais, páginas da web, desinstaladores e atalhos de jogos que a fonte própria já cobre.
fn irrelevante(nome: &str, aumid: &str) -> bool {
    let (nome, aumid) = (nome.to_lowercase(), aumid.to_lowercase());
    let documento = [".chm", ".txt", ".htm", ".html", ".pdf", ".url", ".rtf"]
        .iter()
        .any(|extensao| aumid.ends_with(extensao));
    let link = ["http:", "https:", "steam:", "com.epicgames.launcher:"]
        .iter()
        .any(|esquema| aumid.starts_with(esquema));
    let desinstalador = nome.starts_with("uninstall ")
        || nome.starts_with("desinstalar ")
        || nome == "uninstall"
        || nome == "desinstalar";
    documento || link || desinstalador
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn descarta_ruido_do_menu() {
        assert!(irrelevante("7-Zip Help", r"{6D80}\7-Zip\7-zip.chm"));
        assert!(irrelevante("Desinstalar X", "x"));
        assert!(irrelevante("Celeste", "steam://rungameid/504230"));
        assert!(!irrelevante("BCUninstaller", r"{6D80}\BCUninstaller.exe"));
    }

    #[test]
    fn reconhece_jogo_pela_identidade_completa() {
        let jogos = HashSet::from(["Estudio.Jogo".to_owned()]);
        assert!(e_jogo_xbox("Estudio.Jogo_8wekyb!Game", &jogos));
        assert!(!e_jogo_xbox("Estudio.Jogo2_8wekyb!Game", &jogos));
        assert!(!e_jogo_xbox("Estudio.Jogo", &jogos));
    }
}
