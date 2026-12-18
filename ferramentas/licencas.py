"""Reúne as licenças dos componentes que vão dentro do executável.

Uso: python ferramentas/licencas.py SAIDA.txt
"""

import glob
import json
import os
import subprocess
import sys


def executar(*comando):
    return subprocess.run(comando, check=True, capture_output=True, encoding="utf-8").stdout


def ler(caminho):
    with open(caminho, encoding="utf-8") as arquivo:
        return arquivo.read().replace("\r\n", "\n").strip()


def do_executavel(dados):
    """Dependências normais, sem as que só rodam durante a compilação."""
    pacotes = {p["id"]: p for p in dados["packages"]}
    nos = {n["id"]: n for n in dados["resolve"]["nodes"]}
    raiz = dados["resolve"]["root"]
    vistos, fila = set(), [raiz]
    while fila:
        atual = fila.pop()
        if atual in vistos:
            continue
        vistos.add(atual)
        for dep in nos[atual]["deps"]:
            normal = any(tipo["kind"] is None for tipo in dep["dep_kinds"])
            macro = any("proc-macro" in alvo["kind"] for alvo in pacotes[dep["pkg"]]["targets"])
            if normal and not macro:
                fila.append(dep["pkg"])
    vistos.discard(raiz)
    return sorted((pacotes[i] for i in vistos), key=lambda p: p["name"])


def licenca(pasta):
    nomes = sorted(os.listdir(pasta))
    mit = [n for n in nomes if n.lower().startswith("license-mit")]
    outras = [n for n in nomes if n.lower().startswith("licen")]
    return os.path.join(pasta, (mit or outras)[0]) if mit or outras else None


def main(saida):
    dados = json.loads(executar("cargo", "metadata", "--format-version", "1", "--locked"))
    textos, faltando = {}, []
    for pacote in do_executavel(dados):
        arquivo = licenca(os.path.dirname(pacote["manifest_path"]))
        nome = f'{pacote["name"]} {pacote["version"]}'
        if arquivo:
            textos.setdefault(ler(arquivo), []).append(nome)
        else:
            faltando.append(nome)

    rust = executar("rustc", "--print", "sysroot").strip()
    padrao = sorted(glob.glob(f"{rust}/share/doc/**/LICENSE-MIT*", recursive=True))
    if padrao:
        textos.setdefault(ler(padrao[0]), []).append("Biblioteca padrão do Rust")
    else:
        faltando.append("Biblioteca padrão do Rust")
    if faltando:
        sys.exit("sem licença encontrada: " + ", ".join(faltando))

    linha = "=" * 80
    with open(saida, "w", encoding="utf-8", newline="\r\n") as arquivo:
        arquivo.write("O FinLauncher inclui os componentes abaixo, usados sob a licença MIT.\n")
        for texto, nomes in textos.items():
            arquivo.write(f"\n{linha}\n{', '.join(nomes)}\n{linha}\n\n{texto}\n")


if __name__ == "__main__":
    if len(sys.argv) != 2:
        sys.exit(__doc__)
    main(sys.argv[1])
