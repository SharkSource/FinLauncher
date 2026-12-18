<p align="center">
  <img src="assets/logo.png" width="128" alt="Logo do FinLauncher: uma barbatana de tubarão">
</p>

<h1 align="center">FinLauncher</h1>

Lançador leve de apps, jogos e atalhos para Windows, em Rust e WinUI 3, em 64 e 32 bits.

**[Baixar a versão mais recente](https://github.com/SharkSource/FinLauncher/releases/latest)**

- **Biblioteca**: grade ou lista com Menu Iniciar, apps da Store, Steam, Xbox/Game Pass, Epic e GOG,
  além de arquivos, pastas e endereços adicionados por você (botão *Adicionar* ou arrastar e
  soltar).
- **Categorias**: cada item é classificado sozinho pelo programa que abre (Jogos, Internet,
  Desenvolvimento, Sistema…). Para mudar ou criar uma categoria, clique com o botão direito no item.
  A lista pode ser filtrada por categoria e origem e ordenada por nome ou uso.
- **Favoritos**: passe o mouse sobre um item e clique na estrela. Eles abrem a tela *Tudo* e a busca
  rápida, onde ficam lado a lado: as setas escolhem, `Enter` abre, e `Ctrl + 1` a `Ctrl + 9` abrem direto.
  Para mudar a ordem, clique com o botão direito.
- **Busca rápida**: `Ctrl + Alt + Espaço` em qualquer lugar. `Enter` abre, `Ctrl + Enter` abre como
  administrador, `Esc` fecha. O atalho pode ser trocado nos ajustes.
- **Arquivos**: a busca rápida também encontra arquivos e pastas pelo nome, em todos os discos do
  computador, inclusive os removíveis. `Enter` abre e `Ctrl + Enter` mostra no Explorador. Ficam de
  fora os itens ocultos, as pastas do Windows e de programas e as geradas por ferramentas, como
  `node_modules`. Para filtrar, acrescente a extensão (`relatorio .pdf`) ou `pasta:` (`fotos pasta:`).
  Os mais abertos sobem.
- **Calculadora**: `1250/12`, `15% de 320` ou `200 + 10%`; `Enter` copia o resultado. Os números são
  lidos como em português: `1.250` é mil duzentos e cinquenta, e `1,25` tem decimais.
- **Ações do Windows**: digite `bloquear`, `suspender`, `reiniciar`, `desligar` ou `lixeira`. As três
  últimas pedem um segundo `Enter`.
- **Google**: comece com `?`, como em `?previsão do tempo`, para pesquisar no navegador padrão.
- **Comandos**: na busca rápida, comece com `/`, como em `/ipconfig` ou `/%APPDATA%`. Programas com
  janela, pastas e endereços abrem direto; o resto roda no PowerShell, em um terminal que continua
  aberto. O que você digita não é gravado.

## Como fica leve

O mesmo executável tem dois papéis:

| Processo | O que é | Quando existe |
| --- | --- | --- |
| Residente | Win32 puro: bandeja e atalho global, sem timers | Sempre |
| Interface | WinUI 3, um processo por janela | Só enquanto a janela está aberta |

O WinUI não descarrega da memória de um processo; por isso a interface encerra ao ser fechada. As
fontes são varridas quando a biblioteca abre (ou quando o cache da busca passa de 10 minutos), e as
miniaturas ficam em disco já reduzidas.

## Compilar

Requer Rust 1.95+, as ferramentas C++ do Visual Studio, o SDK do Windows e o
[Windows App Runtime](https://learn.microsoft.com/windows/apps/windows-app-sdk/downloads) 2.6.4 ou
mais novo, que também precisa estar instalado na máquina de quem usa.

```sh
cargo build --release   # target/x86_64-pc-windows-msvc/release/finlauncher.exe
cargo test

# 32 bits: target/i686-pc-windows-msvc/release/finlauncher.exe
rustup target add i686-pc-windows-msvc
cargo build --release --target i686-pc-windows-msvc
```

A versão de 32 bits é para o Windows de 32 bits e usa o Windows App Runtime x86. No Windows de 64
bits, use a de 64.

Para gerar os zips e o instalador, com o [Inno Setup 6](https://jrsoftware.org/isinfo.php) instalado,
use `ferramentas/empacotar.ps1`. No GitHub, enviar uma tag `v1.2.3`, igual à versão do `Cargo.toml`,
faz o mesmo e publica a versão.

| Argumento | Efeito |
| --- | --- |
| (nenhum) | Inicia o residente, se preciso, e abre a biblioteca |
| `--busca` | Inicia o residente, se preciso, e abre a busca rápida |
| `--bandeja` | Só o residente |
| `--arquivos` | Atualiza as listas de arquivos; com um texto em seguida, pesquisa nelas |
| `--varrer` | Lista na saída padrão o que foi encontrado (use com `\| more`) |

Os dados ficam em `%LOCALAPPDATA%\FinLauncher`; a variável `FINLAUNCHER_DADOS` aponta outra pasta, útil em
testes.

## Código

- `src/residente.rs`: bandeja, atalho global e criação dos processos de interface
- `src/catalogo/`: uma fonte por arquivo
- `src/comando.rs`: comandos da busca rápida
- `src/categoria.rs`: regras das categorias automáticas (para ensinar um programa novo, inclua o
  nome dele em `REGRAS`)
- `src/ordem.rs`: critérios de classificação
- `src/imagens.rs`: extração e redução de ícones e capas
- `src/dados.rs`: preferências e cache
- `src/ui/`: telas em [`windows-reactor`](https://crates.io/crates/windows-reactor) (preview da
  Microsoft: a API pode mudar entre versões)

## Licença

[PolyForm Noncommercial 1.0.0](LICENSE.md): uso, modificação e distribuição livres para fins não
comerciais. O uso comercial depende de autorização do autor.
