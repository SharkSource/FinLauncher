<p align="center">
  <img src="assets/logo.png" width="128" alt="Logo do FinLauncher: uma barbatana de tubarão">
</p>

<h1 align="center">FinLauncher</h1>

Lançador leve de apps, jogos e atalhos para Windows, em Rust e WinUI 3, em 64 e 32 bits.

**[Baixar a versão mais recente](https://github.com/SharkSource/FinLauncher/releases/latest)**

## Instalar

Na página da versão, baixe um destes arquivos:

- **`finlauncher-…-instalador.exe`** (recomendado): escolhe entre 64 e 32 bits e instala só para o seu
  usuário, sem precisar de administrador. Se faltar o Windows App Runtime, ele o baixa da Microsoft;
  essa parte pode pedir permissão. Para remover, use *Aplicativos instalados*, nas Configurações do
  Windows.
- **`finlauncher-…-x64.zip`** ou **`…-x86.zip`**: sem instalação, para quem já tem o
  [Windows App Runtime](https://learn.microsoft.com/windows/apps/windows-app-sdk/downloads) 2.6.4 ou
  mais novo.

Requer o Windows 10 1809 ou mais novo. O programa não tem assinatura digital, então o Windows pode
exibir um aviso na primeira vez. As somas SHA-256 acompanham cada versão.

Para atualizar, abra *Ajustes*, clique em *Verificar atualizações* e rode o instalador novo. Os
favoritos e as preferências são mantidos.

## Busca rápida

`Ctrl + Alt + Espaço` abre a busca em qualquer lugar; a combinação pode ser trocada nos *Ajustes*.

| Digite | Para |
| --- | --- |
| `bloco` | Abrir apps, jogos e atalhos |
| `relatorio` | Encontrar arquivos e pastas pelo nome, em todos os discos |
| `relatorio .pdf` ou `fotos pasta:` | Ver só um tipo de arquivo ou só pastas |
| `1250/12`, `15% de 320` ou `200 + 10%` | Calcular; `Enter` copia o resultado |
| `bloquear`, `suspender`, `reiniciar`, `desligar` ou `lixeira` | Comandar o Windows; as três últimas pedem um segundo `Enter` |
| `?previsão do tempo` | Pesquisar no Google, no navegador padrão |
| `/ipconfig` ou `/%APPDATA%` | Executar um comando ou abrir uma pasta |

| Tecla | Efeito |
| --- | --- |
| `Enter` | Abre |
| `Ctrl + Enter` | Abre como administrador; em arquivos, mostra no Explorador |
| `Ctrl + 1` a `Ctrl + 9` | Abre um favorito direto |
| Setas | Escolhem o item |
| `Esc` | Fecha |

- **Favoritos**: aparecem lado a lado antes de você digitar, na ordem que escolher. O botão direito
  em um item o adiciona, remove ou muda de lugar.
- **Arquivos**: inclui os discos removíveis, e os mais abertos sobem. Ficam de fora os itens ocultos,
  as pastas do Windows e de programas e as geradas por ferramentas, como `node_modules`.
- **Calculadora**: os números são lidos como em português. `1.250` é mil duzentos e cinquenta, e
  `1,25` tem decimais.
- **Comandos**: programas com janela, pastas e endereços abrem direto; o resto roda no PowerShell, em
  um terminal que continua aberto.

## Biblioteca

- **Fontes**: Menu Iniciar, apps da Store, Steam, Xbox/Game Pass, Epic e GOG, além de arquivos,
  pastas e endereços adicionados por você (botão *Adicionar* ou arrastar e soltar).
- **Categorias**: cada item é classificado sozinho pelo programa que abre (Jogos, Internet,
  Desenvolvimento, Sistema…). Para mudar ou criar uma categoria, clique com o botão direito no item.
- **Exibição**: grade ou lista, com filtros por categoria e origem e ordem por nome ou uso.
- **Favoritos**: passe o mouse sobre um item e clique na estrela. Eles abrem a tela *Tudo* e são os
  mesmos da busca rápida.

## Privacidade

Os dados ficam só no computador, em `%LOCALAPPDATA%\FinLauncher`: preferências, favoritos, contagem de
uso, a lista de apps e seus ícones, as listas de nomes de arquivos e os caminhos dos 200 últimos
abertos pela busca. Os comandos e as pesquisas que você digita não são gravados.

O FinLauncher só acessa a internet quando você clica em *Verificar atualizações*. As pesquisas no
Google são abertas pelo navegador.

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
use `ferramentas/empacotar.ps1`. No GitHub, cada envio ao `master` é testado em 64 e 32 bits, e uma
tag `v1.2.3`, igual à versão do `Cargo.toml`, gera os pacotes, testa o instalador em uma máquina limpa
e publica a versão.

| Argumento | Efeito |
| --- | --- |
| (nenhum) | Inicia o residente, se preciso, e abre a biblioteca |
| `--busca` | Inicia o residente, se preciso, e abre a busca rápida |
| `--bandeja` | Só o residente |
| `--arquivos` | Atualiza as listas de arquivos; com um texto em seguida, pesquisa nelas |
| `--varrer` | Lista na saída padrão o que foi encontrado (use com `\| more`) |

A variável `FINLAUNCHER_DADOS` aponta outra pasta para os dados, útil em testes.

## Código

- `src/residente.rs`: bandeja, atalho global e criação dos processos de interface
- `src/ui/`: telas em [`windows-reactor`](https://crates.io/crates/windows-reactor) (preview da
  Microsoft: a API pode mudar entre versões)
- `src/catalogo/`: uma fonte por arquivo
- `src/categoria.rs`: regras das categorias automáticas (para ensinar um programa novo, inclua o
  nome dele em `REGRAS`)
- `src/busca.rs` e `src/ordem.rs`: classificação dos resultados e da biblioteca
- `src/arquivos.rs`: listas e pesquisa de arquivos
- `src/comando.rs`, `src/conta.rs`, `src/acoes.rs` e `src/web.rs`: comandos, calculadora, ações do
  Windows e Google
- `src/imagens.rs`: extração e redução de ícones e capas
- `src/dados.rs`: preferências e cache
- `src/atualizacao.rs`: consulta à versão mais recente
- `instalador/`, `ferramentas/` e `.github/workflows/`: instalador, empacotamento e automação

## Licença

[PolyForm Noncommercial 1.0.0](LICENSE.md): uso, modificação e distribuição livres para fins não
comerciais. O uso comercial depende de autorização do autor.
