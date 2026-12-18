//! Pesquisa de arquivos e pastas pelo nome, em todos os discos do computador.
//!
//! O índice do Windows costuma cobrir só a pasta do usuário, então o FinLauncher mantém uma lista
//! de nomes por disco. Quem a refaz é um processo curto e de baixa prioridade, iniciado pela busca
//! rápida quando a lista envelhece. O residente não participa, e nada vigia os discos.
//!
//! Cada lista é um texto: a linha de uma pasta começa com `>` e traz o caminho completo; as
//! seguintes são os nomes dentro dela, com `\` no fim quando são pastas. `>` e `\` não existem em
//! nomes do Windows.

use crate::dados::Uso;
use crate::{busca, dados};
use std::cmp::Reverse;
use std::collections::BTreeMap;
use std::fs::{self, File};
use std::io::{self, BufRead, BufReader, Write};
use std::os::windows::fs::{MetadataExt, OpenOptionsExt};
use std::path::{Path, PathBuf};
use std::process::{ChildStdout, Command, Stdio};
use std::time::Duration;
use windows::Win32::Storage::FileSystem::{FILE_ATTRIBUTE_HIDDEN, GetDriveTypeW, GetLogicalDrives};
use windows::Win32::System::Diagnostics::Debug::{SEM_FAILCRITICALERRORS, SetErrorMode};
use windows::Win32::System::Threading::{
    GetCurrentProcess, PROCESS_MODE_BACKGROUND_BEGIN, SetPriorityClass,
};
use windows::core::HSTRING;

pub const ARGUMENTO: &str = "--arquivos";
/// Com menos letras, quase tudo combinaria.
pub const MINIMO_DE_LETRAS: usize = 2;
const VALIDADE: Duration = Duration::from_secs(60);

/// Na raiz de um disco, pastas do sistema e de programas, que já aparecem como aplicativos.
const IGNORADAS_NA_RAIZ: [&str; 6] = [
    "Windows",
    "Windows.old",
    "Program Files",
    "Program Files (x86)",
    "ProgramData",
    "PerfLogs",
];
/// Pastas geradas por ferramentas, com milhares de arquivos que ninguém procura pelo nome.
const IGNORADAS: [&str; 2] = ["node_modules", "__pycache__"];
/// Marca, por convenção, pastas que podem ser recriadas, como a `target` do Cargo.
const MARCA_DE_CACHE: &str = "CACHEDIR.TAG";

#[derive(Clone, Debug, PartialEq)]
pub struct Achado {
    pub nome: String,
    pub pasta: String,
    pub e_pasta: bool,
}

impl Achado {
    pub fn caminho(&self) -> PathBuf {
        Path::new(&self.pasta).join(&self.nome)
    }
}

/// As listas gravadas dos discos presentes.
pub fn carregar() -> Vec<String> {
    discos()
        .filter_map(|disco| fs::read_to_string(dados::lista_de_arquivos(disco)).ok())
        .collect()
}

/// Avisa a cada disco que termina de ser listado.
pub struct Andamento(BufReader<ChildStdout>);

impl Andamento {
    /// Espera o próximo disco; `false` quando não há mais nenhum.
    pub fn esperar(&mut self) -> bool {
        self.0.read_line(&mut String::new()).is_ok_and(|n| n > 0)
    }
}

/// Inicia o processo que refaz as listas vencidas; `None` quando estão todas em dia.
pub fn atualizar() -> Option<Andamento> {
    vencidos().next()?;
    let processo = Command::new(std::env::current_exe().ok()?)
        .arg(ARGUMENTO)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .ok()?;
    processo
        .stdout
        .map(|saida| Andamento(BufReader::new(saida)))
}

/// Refaz as listas vencidas. Roda em um processo próprio, que continua até o fim mesmo que a busca
/// rápida se feche: o primeiro percurso de um disco mecânico pode levar dezenas de segundos.
pub fn listar() {
    // O Windows solta a trava quando o processo termina, seja como for.
    let Ok(_trava) = File::options()
        .write(true)
        .create(true)
        .truncate(false)
        .share_mode(0)
        .open(dados::trava_dos_arquivos())
    else {
        return;
    };
    // Um leitor de cartões vazio é um erro comum, e não um aviso do Windows na tela.
    unsafe { SetErrorMode(SEM_FAILCRITICALERRORS) };
    // Cede o disco e o processador a qualquer outro programa.
    let _ = unsafe { SetPriorityClass(GetCurrentProcess(), PROCESS_MODE_BACKGROUND_BEGIN) };
    std::thread::scope(|escopo| {
        for disco in vencidos() {
            escopo.spawn(move || {
                let gravada = percorrer(&raiz(disco))
                    .and_then(|lista| dados::salvar_lista_de_arquivos(disco, &lista));
                if gravada.is_ok() {
                    // Se a busca rápida já se fechou, não há a quem avisar.
                    let _ = writeln!(io::stdout(), "{disco}");
                }
            });
        }
    });
}

fn vencidos() -> impl Iterator<Item = char> {
    discos().filter(|&disco| {
        dados::idade(&dados::lista_de_arquivos(disco)).is_none_or(|idade| idade > VALIDADE)
    })
}

/// Todos os discos do computador, inclusive os removíveis. As unidades de rede ficam de fora.
fn discos() -> impl Iterator<Item = char> {
    const DRIVE_REMOVABLE: u32 = 2;
    const DRIVE_FIXED: u32 = 3;
    let presentes = unsafe { GetLogicalDrives() };
    ('A'..='Z')
        .enumerate()
        .filter(move |(bit, _)| presentes & (1 << bit) != 0)
        .map(|(_, disco)| disco)
        .filter(|&disco| {
            let tipo = unsafe { GetDriveTypeW(&HSTRING::from(raiz(disco))) };
            matches!(tipo, DRIVE_REMOVABLE | DRIVE_FIXED)
        })
}

fn raiz(disco: char) -> String {
    format!(r"{disco}:\")
}

fn percorrer(raiz: &str) -> io::Result<String> {
    // Sem acesso à raiz, a lista anterior vale mais que uma vazia.
    fs::read_dir(raiz)?;
    let mut lista = String::new();
    let mut pendentes = vec![PathBuf::from(raiz)];
    while let Some(pasta) = pendentes.pop() {
        let (Ok(entradas), Some(caminho)) = (fs::read_dir(&pasta), pasta.to_str()) else {
            continue;
        };
        let (inicio, antes) = (lista.len(), pendentes.len());
        lista.extend([">", caminho, "\n"]);
        let vazia = lista.len();
        for entrada in entradas.flatten() {
            let (Ok(nome), Ok(dados)) = (entrada.file_name().into_string(), entrada.metadata())
            else {
                continue;
            };
            if nome == MARCA_DE_CACHE {
                lista.truncate(inicio);
                pendentes.truncate(antes);
                break;
            }
            let oculto = dados.file_attributes() & FILE_ATTRIBUTE_HIDDEN.0 != 0;
            if oculto || nome.contains(char::is_control) {
                continue;
            }
            let e_pasta = dados.is_dir();
            if e_pasta {
                let ignorada = |nomes: &[&str]| nomes.iter().any(|n| n.eq_ignore_ascii_case(&nome));
                if nome.starts_with('.')
                    || ignorada(&IGNORADAS)
                    || (pasta == Path::new(raiz) && ignorada(&IGNORADAS_NA_RAIZ))
                {
                    continue;
                }
                // Junções e links simbólicos não são pastas aqui, o que evita voltas sem fim.
                pendentes.push(entrada.path());
            }
            lista.extend([nome.as_str(), if e_pasta { "\\\n" } else { "\n" }]);
        }
        if lista.len() == vazia {
            lista.truncate(inicio);
        }
    }
    Ok(lista)
}

/// O que foi digitado, sem os filtros: `relatorio .pdf` ou `fotos pasta:`.
struct Pedido {
    texto: String,
    extensoes: Vec<String>,
    so_pastas: bool,
}

impl Pedido {
    fn novo(consulta: &str) -> Self {
        let mut pedido = Self {
            texto: String::new(),
            extensoes: Vec::new(),
            so_pastas: false,
        };
        let mut palavras = Vec::new();
        let consulta = busca::normalizar(consulta);
        for mut palavra in consulta.split_whitespace() {
            if let Some(resto) = palavra.strip_prefix("pasta:") {
                pedido.so_pastas = true;
                palavra = resto;
            }
            match palavra.strip_prefix('.') {
                Some(extensao)
                    if !extensao.is_empty() && extensao.chars().all(char::is_alphanumeric) =>
                {
                    pedido.extensoes.push(extensao.to_owned());
                }
                _ if palavra.is_empty() => {}
                _ => palavras.push(palavra),
            }
        }
        pedido.texto = palavras.join(" ");
        pedido
    }

    fn tem_filtro(&self) -> bool {
        self.so_pastas || !self.extensoes.is_empty()
    }

    fn aceita(&self, nome: &str, e_pasta: bool) -> bool {
        if self.so_pastas && !e_pasta {
            return false;
        }
        self.extensoes.is_empty()
            || (!e_pasta
                && nome
                    .rsplit_once('.')
                    .is_some_and(|(_, fim)| self.extensoes.iter().any(|extensao| extensao == fim)))
    }
}

/// A consulta restringe o tipo do arquivo.
pub fn tem_filtro(consulta: &str) -> bool {
    Pedido::novo(consulta).tem_filtro()
}

/// Os melhores resultados primeiro; entre iguais, os mais usados, os menos profundos e os de nome
/// mais curto.
pub fn buscar(
    consulta: &str,
    listas: &[String],
    usos: &BTreeMap<String, Uso>,
    limite: usize,
) -> Vec<Achado> {
    let pedido = Pedido::novo(consulta);
    if pedido.texto.chars().count() < MINIMO_DE_LETRAS && !pedido.tem_filtro() {
        return Vec::new();
    }
    let palavras: Vec<&str> = pedido.texto.split(' ').collect();
    let mut caminho = String::new();
    let mut achados = Vec::new();
    let mut chave = String::new();
    for lista in listas {
        let (mut pasta, mut nivel) = ("", 0);
        for linha in lista.lines() {
            if let Some(caminho) = linha.strip_prefix('>') {
                pasta = caminho;
                nivel = caminho.matches('\\').count();
                continue;
            }
            let nome = linha.strip_suffix('\\').unwrap_or(linha);
            if nome.is_ascii() {
                chave.clear();
                chave.push_str(nome);
                chave.make_ascii_lowercase();
            } else {
                chave = busca::normalizar(nome);
            }
            if !pedido.aceita(&chave, nome.len() != linha.len()) {
                continue;
            }
            if let Some(mut pontos) = pontuar(&pedido.texto, &palavras, &chave) {
                if !usos.is_empty() {
                    caminho.clear();
                    caminho.push_str(pasta);
                    if !pasta.ends_with('\\') {
                        caminho.push('\\');
                    }
                    caminho.push_str(nome);
                    // Como nos apps, o uso não supera uma combinação melhor.
                    pontos += usos.get(&caminho).map_or(0, |uso| uso.vezes.min(9) * 10);
                }
                achados.push((Reverse(pontos), nivel, nome.len(), pasta, linha));
            }
        }
    }
    achados.sort_unstable();
    achados.truncate(limite);
    achados
        .into_iter()
        .map(|(_, _, _, pasta, linha)| Achado {
            nome: linha.trim_end_matches('\\').to_owned(),
            pasta: pasta.to_owned(),
            e_pasta: linha.ends_with('\\'),
        })
        .collect()
}

/// Sem as combinações soltas que servem aos apps (iniciais, letras salteadas): entre milhares de
/// arquivos, elas só trariam ruído.
fn pontuar(consulta: &str, palavras: &[&str], nome: &str) -> Option<u32> {
    if consulta.is_empty() {
        // Só o filtro foi digitado, e tudo o que ele aceita serve.
        return Some(100);
    }
    let sem_extensao = nome.rsplit_once('.').map_or(nome, |(inicio, _)| inicio);
    if sem_extensao == consulta {
        return Some(1000);
    }
    busca::pontuar_trecho(consulta, nome).or_else(|| {
        (palavras.len() > 1 && palavras.iter().all(|palavra| nome.contains(palavra))).then_some(300)
    })
}

#[cfg(test)]
mod testes {
    use super::*;

    fn nomes(consulta: &str, lista: &str) -> Vec<String> {
        buscar(consulta, &[lista.to_owned()], &BTreeMap::new(), 10)
            .into_iter()
            .map(|achado| achado.caminho().to_string_lossy().into_owned())
            .collect()
    }

    #[test]
    fn ordena_por_combinacao_e_profundidade() {
        let lista = ">D:\\\nnotas\\\nMeu Relatório.docx\n>D:\\notas\nrelatorio.pdf\nRelatório 2024 final.pdf\nsub\\\n>D:\\notas\\sub\nrelatorio.pdf\n";
        assert_eq!(
            nomes("relatorio", lista),
            [
                r"D:\notas\relatorio.pdf",
                r"D:\notas\sub\relatorio.pdf",
                r"D:\notas\Relatório 2024 final.pdf",
                r"D:\Meu Relatório.docx",
            ]
        );
        assert_eq!(
            nomes("final relatório", lista),
            [r"D:\notas\Relatório 2024 final.pdf"]
        );
        let pasta = &buscar("notas", &[lista.to_owned()], &BTreeMap::new(), 10)[0];
        assert!(pasta.e_pasta && pasta.nome == "notas");
    }

    #[test]
    fn ignora_consultas_curtas_e_letras_salteadas() {
        let lista = ">D:\\\nabacate.txt\n";
        assert!(nomes("a", lista).is_empty());
        assert!(nomes("", lista).is_empty());
        assert!(nomes("bct", lista).is_empty());
        assert_eq!(nomes("ab", lista), [r"D:\abacate.txt"]);
    }

    #[test]
    fn filtra_por_tipo() {
        let lista = ">D:\\\nfotos\\\nfotos.pdf\nfotos.PDF.txt\nFOTOS.TXT\noutro.pdf\n.gitignore\n";
        assert_eq!(nomes("fotos .pdf", lista), [r"D:\fotos.pdf"]);
        assert_eq!(nomes(".pdf", lista), [r"D:\fotos.pdf", r"D:\outro.pdf"]);
        assert_eq!(nomes(".PDF outro", lista), [r"D:\outro.pdf"]);
        assert_eq!(nomes("fotos pasta:", lista), [r"D:\fotos"]);
        assert_eq!(nomes("pasta:fotos", lista), [r"D:\fotos"]);
        assert_eq!(nomes(".gitignore", lista), [r"D:\.gitignore"]);
        assert_eq!(nomes("outro .pdf .txt", lista), [r"D:\outro.pdf"]);
        for filtrada in [".pdf", "pasta:", "x .pdf"] {
            assert!(tem_filtro(filtrada), "{filtrada}");
        }
        for comum in ["node.js", "...", ". .", "pasta", ""] {
            assert!(!tem_filtro(comum), "{comum}");
        }
    }

    #[test]
    fn o_uso_desempata_sem_superar_uma_combinacao_melhor() {
        let lista = ">D:\\\nnota a.txt\nnota b.txt\numa nota.txt\n>D:\\x\nnota c.txt\n";
        let usos = [
            (r"D:\x\nota c.txt", 2),
            (r"D:\nota b.txt", 1),
            (r"D:\uma nota.txt", 999),
        ]
        .map(|(caminho, vezes)| (caminho.to_owned(), Uso { vezes, ultimo: 1 }))
        .into();
        let achados: Vec<_> = buscar("nota", &[lista.to_owned()], &usos, 10)
            .into_iter()
            .map(|achado| achado.nome)
            .collect();
        assert_eq!(
            achados,
            ["nota c.txt", "nota b.txt", "nota a.txt", "uma nota.txt"]
        );
    }

    #[test]
    fn percorre_sem_pastas_geradas() {
        let raiz =
            std::env::temp_dir().join(format!("finlauncher-arquivos-{}", std::process::id()));
        for pasta in [
            r"docs\vazia",
            r"node_modules\pacote",
            ".git",
            r"projeto\target\debug",
            "Windows",
            r"docs\Windows",
        ] {
            fs::create_dir_all(raiz.join(pasta)).unwrap();
        }
        for arquivo in [
            r"docs\ação.txt",
            r"node_modules\pacote\a.js",
            r".git\config",
            r"projeto\target\CACHEDIR.TAG",
            r"projeto\target\debug\x.exe",
            r"Windows\y.exe",
            r"docs\Windows\z.txt",
        ] {
            fs::write(raiz.join(arquivo), b"x").unwrap();
        }
        let lista = percorrer(raiz.to_str().unwrap());
        fs::remove_dir_all(&raiz).unwrap();
        let lista = lista.unwrap();

        let mut nomes: Vec<&str> = lista.lines().filter(|l| !l.starts_with('>')).collect();
        nomes.sort_unstable();
        assert_eq!(
            nomes,
            [
                "Windows\\",
                "ação.txt",
                "docs\\",
                "projeto\\",
                "target\\",
                "vazia\\",
                "z.txt"
            ]
        );
        assert!(percorrer(raiz.to_str().unwrap()).is_err());
    }
}
