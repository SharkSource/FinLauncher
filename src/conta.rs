//! Calculadora da busca rápida: `1250/12`, `(3 + 4) x 2`, `15% de 320`, `200 + 10%`.

/// Além disso não é mais uma conta digitada, e o limite também contém a recursão.
const MAXIMO_DE_PARTES: usize = 200;

#[derive(Clone, Copy, Debug, PartialEq)]
enum Parte {
    Numero(f64),
    Sinal(char),
    Abre,
    Fecha,
    Porcento,
}

/// Um valor e se ele veio de uma porcentagem, que em somas incide sobre o outro lado.
type Valor = (f64, bool);

/// O resultado, quando o texto inteiro é uma conta com ao menos uma operação.
pub fn calcular(texto: &str) -> Option<f64> {
    if parece_data(texto.trim()) {
        return None;
    }
    let mut leitor = Leitor {
        partes: separar(texto)?,
        posicao: 0,
        operacoes: 0,
    };
    let (valor, _) = leitor.soma()?;
    let completo = leitor.posicao == leitor.partes.len() && leitor.operacoes > 0;
    (completo && valor.is_finite()).then_some(valor)
}

/// Em português: vírgula nos decimais e, se pedido, ponto nos milhares.
pub fn formatar(valor: f64, milhares: bool) -> String {
    if valor == 0.0 {
        return "0".into();
    }
    let grandeza = valor.abs().log10().floor() as i32;
    if !(-6..15).contains(&grandeza) {
        return format!("{valor:e}").replace('.', ",");
    }
    // Doze algarismos escondem os restos da conta binária, como em 0,1 + 0,2.
    let casas = (11 - grandeza).clamp(0, 15) as usize;
    let texto = format!("{:.casas$}", valor.abs());
    let (inteira, decimal) = texto.split_once('.').unwrap_or((&texto, ""));
    let mut saida = String::new();
    if valor < 0.0 {
        saida.push('-');
    }
    for (i, digito) in inteira.chars().enumerate() {
        if milhares && i > 0 && (inteira.len() - i).is_multiple_of(3) {
            saida.push('.');
        }
        saida.push(digito);
    }
    let decimal = decimal.trim_end_matches('0');
    if !decimal.is_empty() {
        saida.push(',');
        saida.push_str(decimal);
    }
    saida
}

/// `18/12/2026`, `2026-12-18` e `2026-12` são nomes de arquivos, e não contas.
fn parece_data(texto: &str) -> bool {
    let separador = if texto.contains('/') { '/' } else { '-' };
    let partes: Vec<&str> = texto.split(separador).collect();
    if !partes
        .iter()
        .all(|p| !p.is_empty() && p.bytes().all(|b| b.is_ascii_digit()))
    {
        return false;
    }
    match partes[..] {
        [_, _, _] => true,
        [ano, mes] => {
            separador == '-'
                && ano.len() == 4
                && (ano.starts_with("19") || ano.starts_with("20"))
                && mes.len() == 2
                && ("01"..="12").contains(&mes)
        }
        _ => false,
    }
}

fn separar(texto: &str) -> Option<Vec<Parte>> {
    let mut partes = Vec::new();
    let mut resto = texto.trim();
    while let Some(letra) = resto.chars().next() {
        if partes.len() == MAXIMO_DE_PARTES {
            return None;
        }
        let mut tamanho = letra.len_utf8();
        partes.push(match letra {
            '0'..='9' | ',' | '.' => {
                tamanho = resto
                    .find(|c: char| !matches!(c, '0'..='9' | ',' | '.'))
                    .unwrap_or(resto.len());
                Parte::Numero(numero(&resto[..tamanho])?)
            }
            '+' | '-' | '*' | '/' | '^' => Parte::Sinal(letra),
            '−' => Parte::Sinal('-'),
            'x' | 'X' | '×' => Parte::Sinal('*'),
            '÷' => Parte::Sinal('/'),
            '(' => Parte::Abre,
            ')' => Parte::Fecha,
            '%' => Parte::Porcento,
            'd' | 'D'
                if resto
                    .get(..3)
                    .is_some_and(|p| p.eq_ignore_ascii_case("de ")) =>
            {
                tamanho = 2;
                Parte::Sinal('*')
            }
            _ => return None,
        });
        resto = resto[tamanho..].trim_start();
    }
    Some(partes)
}

/// Aceita `1250,5`, `1.250,50`, `1,250.50` e `0.5`. Sozinho, um ponto antes de três algarismos
/// separa milhares, como se escreve em português: `1.250` é mil duzentos e cinquenta.
fn numero(texto: &str) -> Option<f64> {
    let (virgula, ponto) = (texto.rfind(','), texto.rfind('.'));
    let decimal = match (virgula, ponto) {
        (Some(v), Some(p)) => Some(v.max(p)),
        (Some(v), None) if texto.find(',') == Some(v) => Some(v),
        (None, Some(p)) if sem_milhares(texto, '.').is_none() => Some(p),
        _ => None,
    };
    let (inteira, fracao) = match decimal {
        Some(posicao) => (&texto[..posicao], &texto[posicao + 1..]),
        None => (texto, ""),
    };
    let separador = if inteira.contains(',') { ',' } else { '.' };
    let inteira = if inteira.contains(separador) {
        sem_milhares(inteira, separador)?
    } else {
        inteira.to_owned()
    };
    let algarismos = |parte: &str| parte.bytes().all(|b| b.is_ascii_digit());
    if !algarismos(&inteira) || !algarismos(fracao) || inteira.len() + fracao.len() == 0 {
        return None;
    }
    format!("0{inteira}.{fracao}0").parse().ok()
}

/// Remove os separadores de milhares, se estiverem todos no lugar.
fn sem_milhares(texto: &str, separador: char) -> Option<String> {
    let mut grupos = texto.split(separador);
    let primeiro = grupos.next()?;
    let no_lugar = (1..=3).contains(&primeiro.len())
        && !primeiro.starts_with('0')
        && grupos.all(|grupo| grupo.len() == 3);
    no_lugar.then(|| texto.replace(separador, ""))
}

struct Leitor {
    partes: Vec<Parte>,
    posicao: usize,
    operacoes: usize,
}

impl Leitor {
    fn proxima(&self) -> Option<Parte> {
        self.partes.get(self.posicao).copied()
    }

    fn avancar_se(&mut self, parte: Parte) -> bool {
        let igual = self.proxima() == Some(parte);
        self.posicao += usize::from(igual);
        igual
    }

    fn soma(&mut self) -> Option<Valor> {
        let mut total = self.produto()?;
        while let Some(Parte::Sinal(sinal @ ('+' | '-'))) = self.proxima() {
            self.posicao += 1;
            self.operacoes += 1;
            let (valor, porcentagem) = self.produto()?;
            // "200 + 10%" é 220, como nas calculadoras.
            let parcela = if porcentagem { total.0 * valor } else { valor };
            let parcela = if sinal == '-' { -parcela } else { parcela };
            total = (total.0 + parcela, false);
        }
        Some(total)
    }

    fn produto(&mut self) -> Option<Valor> {
        let mut total = self.com_sinal()?;
        while let Some(Parte::Sinal(sinal @ ('*' | '/'))) = self.proxima() {
            self.posicao += 1;
            self.operacoes += 1;
            let (valor, _) = self.com_sinal()?;
            let resultado = if sinal == '*' {
                total.0 * valor
            } else {
                total.0 / valor
            };
            total = (resultado, false);
        }
        Some(total)
    }

    fn com_sinal(&mut self) -> Option<Valor> {
        if self.avancar_se(Parte::Sinal('-')) {
            let (valor, porcentagem) = self.com_sinal()?;
            return Some((-valor, porcentagem));
        }
        if self.avancar_se(Parte::Sinal('+')) {
            return self.com_sinal();
        }
        self.potencia()
    }

    fn potencia(&mut self) -> Option<Valor> {
        let base = self.termo()?;
        if !self.avancar_se(Parte::Sinal('^')) {
            return Some(base);
        }
        self.operacoes += 1;
        let (expoente, _) = self.com_sinal()?;
        Some((base.0.powf(expoente), false))
    }

    fn termo(&mut self) -> Option<Valor> {
        let mut valor = match self.proxima()? {
            Parte::Numero(numero) => {
                self.posicao += 1;
                (numero, false)
            }
            Parte::Abre => {
                self.posicao += 1;
                let (valor, _) = self.soma()?;
                if !self.avancar_se(Parte::Fecha) {
                    return None;
                }
                (valor, false)
            }
            _ => return None,
        };
        while self.avancar_se(Parte::Porcento) {
            valor = (valor.0 / 100.0, true);
        }
        Some(valor)
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    fn conta(texto: &str) -> Option<String> {
        calcular(texto).map(|valor| formatar(valor, true))
    }

    #[test]
    fn calcula_com_precedencia() {
        for (texto, esperado) in [
            ("1250/12", "104,166666667"),
            ("2 + 3 * 4", "14"),
            ("(2 + 3) x 4", "20"),
            ("10 - 4 - 3", "3"),
            ("-2^2", "-4"),
            ("2^3^2", "512"),
            ("2 * -3", "-6"),
            ("0,1 + 0,2", "0,3"),
            ("1 - 1", "0"),
            ("1000 * 1000", "1.000.000"),
            ("7 ÷ 2", "3,5"),
        ] {
            assert_eq!(conta(texto).as_deref(), Some(esperado), "{texto}");
        }
    }

    #[test]
    fn calcula_porcentagens() {
        for (texto, esperado) in [
            ("15% de 320", "48"),
            ("200 + 10%", "220"),
            ("200 - 10%", "180"),
            ("200 * 10%", "20"),
            ("50% + 50%", "0,75"),
        ] {
            assert_eq!(conta(texto).as_deref(), Some(esperado), "{texto}");
        }
    }

    #[test]
    fn le_numeros_em_portugues_e_em_ingles() {
        for (texto, esperado) in [
            ("1250,5", Some(1250.5)),
            ("1.250,50", Some(1250.5)),
            ("1,250.50", Some(1250.5)),
            ("1.250", Some(1250.0)),
            ("1.250.000", Some(1_250_000.0)),
            ("0.5", Some(0.5)),
            ("0.125", Some(0.125)),
            (",5", Some(0.5)),
            ("12.5", Some(12.5)),
            ("1.2.3", None),
            ("1,2,3", None),
            (".", None),
            ("1.25,5", None),
        ] {
            assert_eq!(numero(texto), esperado, "{texto}");
        }
    }

    #[test]
    fn o_que_nao_e_conta_continua_sendo_busca() {
        for texto in [
            "",
            "42",
            "-5",
            "50%",
            "7-zip",
            "a+b",
            "1 +",
            "(1 + 2",
            "1 + 2)",
            "1 2",
            "1/0",
            "18/12/2026",
            "2026-12-18",
            "2026-12",
            "c++",
            "2 de",
            "1.2.3 + 1",
        ] {
            assert_eq!(conta(texto), None, "{texto}");
        }
        assert_eq!(conta("3000-12").as_deref(), Some("2.988"));
        assert_eq!(calcular(&"(".repeat(100_000)), None);
        assert_eq!(calcular(&format!("{}1+1", "-".repeat(100_000))), None);
    }

    #[test]
    fn formata_extremos() {
        assert_eq!(formatar(1234.5, false), "1234,5");
        assert_eq!(formatar(-1234.5, true), "-1.234,5");
        assert_eq!(formatar(1e20, true), "1e20");
        assert_eq!(formatar(0.000_001, true), "0,000001");
        assert_eq!(formatar(999_999_999_999.0, true), "999.999.999.999");
    }
}
