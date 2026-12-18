//! Critérios de classificação da biblioteca.

use crate::catalogo::Item;
use crate::dados::Usuario;
use serde::{Deserialize, Serialize};
use std::borrow::Borrow;
use std::cmp::Reverse;

#[derive(Clone, Copy, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
pub enum Ordem {
    #[default]
    Nome,
    NomeInvertido,
    MaisUsados,
    Recentes,
}

impl Ordem {
    pub const TODAS: [Self; 4] = [
        Self::Nome,
        Self::NomeInvertido,
        Self::MaisUsados,
        Self::Recentes,
    ];

    pub fn rotulo(self) -> &'static str {
        match self {
            Self::Nome => "Nome (A–Z)",
            Self::NomeInvertido => "Nome (Z–A)",
            Self::MaisUsados => "Mais usados",
            Self::Recentes => "Usados recentemente",
        }
    }

    /// Ordena índices de `itens`, que já está em ordem alfabética: o nome desempata sempre.
    pub fn aplicar<T: Borrow<Item>>(self, indices: &mut [usize], itens: &[T], usuario: &Usuario) {
        let uso = |i: usize| {
            let id = &itens[i].borrow().id;
            usuario.usos.get(id).copied().unwrap_or_default()
        };
        match self {
            Self::Nome => indices.sort_unstable(),
            Self::NomeInvertido => indices.sort_unstable_by_key(|&i| Reverse(i)),
            Self::MaisUsados => indices.sort_by_cached_key(|&i| (Reverse(uso(i).vezes), i)),
            Self::Recentes => indices.sort_by_cached_key(|&i| (Reverse(uso(i).ultimo), i)),
        }
    }
}

#[cfg(test)]
mod testes {
    use super::*;
    use crate::dados::Uso;

    #[test]
    fn classifica_e_desempata_pelo_nome() {
        let itens: Vec<Item> = ["a", "b", "c", "d"]
            .iter()
            .map(|nome| Item::manual(nome, nome).unwrap())
            .collect();
        let mut usuario = Usuario::default();
        usuario.usos.insert(
            "manual:b".into(),
            Uso {
                vezes: 9,
                ultimo: 10,
            },
        );
        usuario.usos.insert(
            "manual:d".into(),
            Uso {
                vezes: 2,
                ultimo: 50,
            },
        );
        let ordenar = |ordem: Ordem| {
            let mut indices = vec![2, 0, 3, 1];
            ordem.aplicar(&mut indices, &itens, &usuario);
            indices
        };
        assert_eq!(ordenar(Ordem::Nome), [0, 1, 2, 3]);
        assert_eq!(ordenar(Ordem::NomeInvertido), [3, 2, 1, 0]);
        assert_eq!(ordenar(Ordem::MaisUsados), [1, 3, 0, 2]);
        assert_eq!(ordenar(Ordem::Recentes), [3, 1, 0, 2]);
    }
}
