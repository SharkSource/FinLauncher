# Lancher

Lançador leve de apps, jogos e atalhos para Windows, em Rust e WinUI 3. Somente 64 bits.

- **Biblioteca**: grade com Menu Iniciar, apps da Store, Steam, Xbox/Game Pass, Epic e GOG, além de
  arquivos, pastas e endereços adicionados por você (botão *Adicionar* ou arrastar e soltar).
- **Busca rápida**: `Ctrl + Alt + Espaço` em qualquer lugar. `Enter` abre, `Ctrl + Enter` abre como
  administrador, `Esc` fecha. O atalho pode ser trocado nos ajustes.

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
cargo build --release   # target/x86_64-pc-windows-msvc/release/lancher.exe
cargo test
```

| Argumento | Efeito |
| --- | --- |
| (nenhum) | Inicia o residente, se preciso, e abre a biblioteca |
| `--busca` | Inicia o residente, se preciso, e abre a busca rápida |
| `--bandeja` | Só o residente |
| `--varrer` | Lista na saída padrão o que foi encontrado (use com `\| more`) |

Os dados ficam em `%LOCALAPPDATA%\Lancher`; a variável `LANCHER_DADOS` aponta outra pasta, útil em
testes.

## Código

- `src/residente.rs`: bandeja, atalho global e criação dos processos de interface
- `src/catalogo/`: uma fonte por arquivo
- `src/imagens.rs`: extração e redução de ícones e capas
- `src/dados.rs`: preferências e cache
- `src/ui/`: telas em [`windows-reactor`](https://crates.io/crates/windows-reactor) (preview da
  Microsoft: a API pode mudar entre versões)
