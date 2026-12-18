//! Leitor mínimo do formato VDF (KeyValues) usado pela Steam.

pub enum Valor {
    Texto(String),
    Bloco(Vec<(String, Valor)>),
}

const PROFUNDIDADE_MAXIMA: usize = 32;

impl Valor {
    pub fn ler(texto: &str) -> Option<Self> {
        Some(Self::Bloco(bloco(&mut texto.chars(), 0)?))
    }

    /// As chaves do VDF não diferenciam maiúsculas.
    pub fn campo(&self, chave: &str) -> Option<&Self> {
        self.campos()
            .iter()
            .find(|(nome, _)| nome.eq_ignore_ascii_case(chave))
            .map(|(_, valor)| valor)
    }

    pub fn texto(&self, chave: &str) -> Option<&str> {
        match self.campo(chave)? {
            Self::Texto(texto) => Some(texto),
            Self::Bloco(_) => None,
        }
    }

    pub fn campos(&self) -> &[(String, Self)] {
        match self {
            Self::Bloco(campos) => campos,
            Self::Texto(_) => &[],
        }
    }
}

enum Simbolo {
    Texto(String),
    Abre,
    Fecha,
}

fn simbolo(entrada: &mut std::str::Chars) -> Option<Simbolo> {
    loop {
        match entrada.next()? {
            '{' => return Some(Simbolo::Abre),
            '}' => return Some(Simbolo::Fecha),
            '"' => {
                let mut texto = String::new();
                loop {
                    match entrada.next()? {
                        '"' => return Some(Simbolo::Texto(texto)),
                        '\\' => match entrada.next()? {
                            'n' => texto.push('\n'),
                            't' => texto.push('\t'),
                            outro => texto.push(outro),
                        },
                        outro => texto.push(outro),
                    }
                }
            }
            '/' => while !matches!(entrada.next(), Some('\n') | None) {},
            _ => {}
        }
    }
}

fn bloco(entrada: &mut std::str::Chars, profundidade: usize) -> Option<Vec<(String, Valor)>> {
    if profundidade > PROFUNDIDADE_MAXIMA {
        return None;
    }
    let mut campos = Vec::new();
    loop {
        let chave = match simbolo(entrada) {
            Some(Simbolo::Texto(chave)) => chave,
            Some(Simbolo::Fecha) if profundidade > 0 => return Some(campos),
            None if profundidade == 0 => return Some(campos),
            _ => return None,
        };
        let valor = match simbolo(entrada)? {
            Simbolo::Texto(texto) => Valor::Texto(texto),
            Simbolo::Abre => Valor::Bloco(bloco(entrada, profundidade + 1)?),
            Simbolo::Fecha => return None,
        };
        campos.push((chave, valor));
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn le_blocos_aninhados_e_escapes() {
        let vdf = Valor::ler("\"A\"\n{ // nota\n \"0\" { \"path\" \"D:\\\\Jogos\" } }").unwrap();
        let pasta = vdf.campo("a").unwrap().campo("0").unwrap();
        assert_eq!(pasta.texto("Path"), Some(r"D:\Jogos"));
    }

    #[test]
    fn recusa_entrada_malformada() {
        assert!(Valor::ler("\"a\" {").is_none());
        assert!(Valor::ler("\"a\" }").is_none());
        assert!(Valor::ler("\"a").is_some_and(|v| v.campos().is_empty()));
        assert!(Valor::ler(&"\"a\" {".repeat(1000)).is_none());
    }
}
