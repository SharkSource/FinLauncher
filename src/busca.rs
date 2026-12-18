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

/// Pontos quando a consulta aparece inteira no nome, ambos já normalizados.
pub fn pontuar_trecho(consulta: &str, nome: &str) -> Option<u32> {
    if nome == consulta {
        return Some(1000);
    }
    if nome.starts_with(consulta) {
        return Some(800);
    }
    if !nome.contains(consulta) {
        return None;
    }
    let inicia_palavra = palavras(nome).any(|palavra| palavra.starts_with(consulta));
    Some(if inicia_palavra { 600 } else { 400 })
}

fn palavras(nome: &str) -> impl Iterator<Item = &str> {
    nome.split(|c: char| !c.is_alphanumeric())
        .filter(|palavra| !palavra.is_empty())
}

/// Como `pontuar_trecho`, mas também aceita as iniciais ("vsc") e letras salteadas.
fn pontuar(consulta: &str, nome: &str) -> Option<u32> {
    let trecho = pontuar_trecho(consulta, nome);
    if trecho.is_some_and(|pontos| pontos > 500) {
        return trecho;
    }
    let iniciais: String = palavras(nome).filter_map(|p| p.chars().next()).collect();
    if iniciais.starts_with(consulta) {
        return Some(500);
    }
    if trecho.is_some() {
        return trecho;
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
/// Sem consulta, devolve só os favoritos, na ordem do usuário.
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
            let favorito = usuario.favoritos.iter().position(|id| *id == item.id);
            if consulta.is_empty() {
                return favorito.map(|posicao| (0, posicao, indice));
            }
            let usos = usuario.usos.get(&item.id).map_or(0, |uso| uso.vezes);
            let favorito = u32::from(favorito.is_some());
            let base = pontuar(&consulta, nome)?;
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

/// Índices dos itens já abertos, dos mais usados aos menos.
pub fn mais_usados(itens: &[Item], usuario: &Usuario, limite: usize) -> Vec<usize> {
    let mut usados: Vec<_> = itens
        .iter()
        .enumerate()
        .filter(|(_, item)| !usuario.ocultos.contains(&item.id))
        .filter_map(|(indice, item)| {
            let uso = usuario.usos.get(&item.id)?;
            Some((std::cmp::Reverse((uso.vezes, uso.ultimo)), indice))
        })
        .collect();
    usados.sort_unstable();
    usados.truncate(limite);
    usados.into_iter().map(|(_, indice)| indice).collect()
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
    fn sem_consulta_so_os_favoritos() {
        let mut usuario = Usuario::default();
        for (id, vezes) in [("manual:usado", 900), ("manual:fav b", 3)] {
            usuario.usos.insert(id.into(), Uso { vezes, ultimo: 1 });
        }
        usuario.favoritos = vec!["manual:fav b".into(), "manual:fav a".into()];
        assert_eq!(
            procurar("", &["Fav A", "Nunca", "Usado", "Fav B"], &usuario),
            ["Fav B", "Fav A"]
        );
        usuario.favoritos.clear();
        assert!(procurar("", &["Fav A", "Usado"], &usuario).is_empty());
    }

    #[test]
    fn mais_usados_sem_os_ocultos_nem_os_nunca_abertos() {
        let itens = ["A", "Nunca", "B", "Oculto", "C"].map(|n| Item::manual(n, n).unwrap());
        let mut usuario = Usuario::default();
        for (id, vezes, ultimo) in [("a", 2, 1), ("b", 2, 9), ("oculto", 99, 1), ("c", 5, 1)] {
            usuario
                .usos
                .insert(format!("manual:{id}"), Uso { vezes, ultimo });
        }
        usuario.ocultos.insert("manual:oculto".into());
        assert_eq!(mais_usados(&itens, &usuario, 9), [4, 2, 0]);
        assert_eq!(mais_usados(&itens, &usuario, 1), [4]);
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
        usuario.ocultos.insert("manual:paint b".into());
        assert_eq!(
            procurar("paint", &["Paint A", "Paint B"], &usuario),
            ["Paint A"]
        );
    }
}
