//! Pesquisa no Google, aberta no navegador padrão.

const PESQUISA: &str = "https://www.google.com/search?q=";

/// O texto em "? texto"; `None` quando não é uma pesquisa na web.
pub fn extrair(texto: &str) -> Option<&str> {
    Some(texto.trim_start().strip_prefix('?')?.trim())
}

pub fn endereco(texto: &str) -> String {
    let mut endereco = String::from(PESQUISA);
    for byte in texto.bytes() {
        if byte.is_ascii_alphanumeric() || b"-._~".contains(&byte) {
            endereco.push(char::from(byte));
        } else {
            endereco.push_str(&format!("%{byte:02X}"));
        }
    }
    endereco
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn so_o_sinal_no_inicio_indica_a_web() {
        assert_eq!(extrair("? clima hoje "), Some("clima hoje"));
        assert_eq!(extrair(" ?"), Some(""));
        assert_eq!(extrair("o que é?"), None);
    }

    #[test]
    fn o_texto_nao_altera_o_endereco() {
        assert_eq!(
            endereco("ação & c#\" /x?y=1"),
            "https://www.google.com/search?q=a%C3%A7%C3%A3o%20%26%20c%23%22%20%2Fx%3Fy%3D1"
        );
    }
}
