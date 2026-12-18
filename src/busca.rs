//! Normalização e classificação da busca.

use crate::catalogo::Item;
use crate::dados::Usuario;

/// Minúsculas e sem acentos, para que "acao" encontre "Ação".
pub fn normalizar(texto: &str) -> String {
    texto
        .chars()
        .flat_map(char::to_lowercase)
        .filter_map(|c| {
            Some(match c {
                'á' | 'à' | 'â' | 'ã' | 'ä' | 'å' => 'a',
                'é' | 'è' | 'ê' | 'ë' => 'e',
                'í' | 'ì' | 'î' | 'ï' => 'i',
                'ó' | 'ò' | 'ô' | 'õ' | 'ö' => 'o',
                'ú' | 'ù' | 'û' | 'ü' => 'u',
                'ç' => 'c',
                'ñ' => 'n',
                '™' | '®' | '©' | '\u{300}'..='\u{36f}' => return None,
                outro => outro,
            })
        })
        .collect()
}

/// Pontos da combinação entre textos já normalizados; `None` quando não combinam.
fn pontuar(consulta: &str, nome: &str) -> Option<u32> {
    if nome == consulta {
        return Some(1000);
    }
    if nome.starts_with(consulta) {
        return Some(800);
    }
    let palavras = || {
        nome.split(|c: char| !c.is_alphanumeric())
            .filter(|p| !p.is_empty())
    };
    if palavras().any(|palavra| palavra.starts_with(consulta)) {
        return Some(600);
    }
    let iniciais: String = palavras().filter_map(|p| p.chars().next()).collect();
    if iniciais.starts_with(consulta) {
        return Some(500);
    }
    if nome.contains(consulta) {
        return Some(400);
    }
    let mut letras = nome.chars();
    let subsequencia = consulta.chars().count() > 2
        && consulta
            .chars()
            .filter(|c| !c.is_whitespace())
            .all(|c| letras.any(|letra| letra == c));
    subsequencia.then_some(100)
}

/// Índices dos itens que combinam, do melhor para o pior.
///
/// Sem consulta, devolve só os já usados, com os mais frequentes primeiro.
pub fn buscar<'a>(
    consulta: &str,
    itens: impl IntoIterator<Item = (usize, &'a Item, &'a str)>,
    usuario: &Usuario,
    limite: usize,
) -> Vec<usize> {
    let consulta = normalizar(consulta.trim());
    let mut achados: Vec<(u32, usize, usize)> = itens
        .into_iter()
        .filter(|(_, item, _)| !usuario.ocultos.contains(&item.id))
        .filter_map(|(indice, item, nome)| {
            let usos = usuario.usos.get(&item.id).map_or(0, |uso| uso.vezes);
            let favorito = u32::from(usuario.favoritos.contains(&item.id));
            let base = if consulta.is_empty() {
                (usos > 0 || favorito > 0).then_some(0)?
            } else {
                pontuar(&consulta, nome)?
            };
            // O uso desempata dentro de uma faixa, mas não supera uma combinação melhor.
            Some((base + usos.min(60) + favorito * 30, nome.len(), indice))
        })
        .collect();
    achados.sort_unstable_by_key(|&(pontos, tamanho, indice)| {
        (std::cmp::Reverse(pontos), tamanho, indice)
    });
    achados.truncate(limite);
    achados.into_iter().map(|(_, _, indice)| indice).collect()
}

#[cfg(test)]
mod testes {
    use super::*;
    use crate::dados::Uso;

    fn procurar(consulta: &str, nomes: &[&str], usuario: &Usuario) -> Vec<String> {
        let itens: Vec<_> = nomes
            .iter()
            .map(|nome| Item::manual(nome, nome).unwrap())
            .collect();
        let chaves: Vec<_> = itens.iter().map(|item| normalizar(&item.nome)).collect();
        let entrada = itens
            .iter()
            .zip(&chaves)
            .enumerate()
            .map(|(i, (item, nome))| (i, item, nome.as_str()));
        buscar(consulta, entrada, usuario, 10)
            .into_iter()
            .map(|i| itens[i].nome.clone())
            .collect()
    }

    #[test]
    fn ignora_acentos_e_caixa() {
        let usuario = Usuario::default();
        assert_eq!(
            procurar("acao", &["Ação Rápida"], &usuario),
            ["Ação Rápida"]
        );
        assert_eq!(normalizar("DOOM™ Eternal"), "doom eternal");
    }

    #[test]
    fn ordena_por_qualidade_da_combinacao() {
        let nomes = ["Xcode", "Visual Studio Code", "Codeblocks", "Nada"];
        assert_eq!(
            procurar("code", &nomes, &Usuario::default()),
            ["Codeblocks", "Visual Studio Code", "Xcode"]
        );
        assert_eq!(
            procurar("vsc", &nomes, &Usuario::default()),
            ["Visual Studio Code"]
        );
    }

    #[test]
    fn uso_desempata_e_ocultos_somem() {
        let mut usuario = Usuario::default();
        usuario.usos.insert(
            "manual:paint b".into(),
            Uso {
                vezes: 5,
                ultimo: 1,
            },
        );
        assert_eq!(
            procurar("paint", &["Paint A", "Paint B"], &usuario),
            ["Paint B", "Paint A"]
        );
        assert_eq!(procurar("", &["Paint A", "Paint B"], &usuario), ["Paint B"]);
        usuario.ocultos.insert("manual:paint b".into());
        assert_eq!(
            procurar("paint", &["Paint A", "Paint B"], &usuario),
            ["Paint A"]
        );
    }
}
