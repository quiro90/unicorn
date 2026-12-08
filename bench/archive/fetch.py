#!/usr/bin/env python3
"""Descarga el corpus del benchmark en el commit fijado por corpus.json.

Uso:
  python bench/archive/fetch.py            # descarga (o verifica) bench/llama.cpp
  python bench/archive/fetch.py --check    # solo verifica, no descarga

Requisitos: git y Python 3 (biblioteca estándar). No indexa: eso lo hace run.py.
La carpeta descargada queda fuera de git (.gitignore).
"""
import argparse
import json
import os
import subprocess
import sys
from pathlib import Path

BENCH = Path(__file__).resolve().parent


def load_corpus():
    with open(BENCH / "corpus.json", encoding="utf-8") as f:
        return json.load(f)


def git(args, cwd=None, check=True):
    r = subprocess.run(["git", *args], cwd=cwd, capture_output=True, text=True)
    if check and r.returncode != 0:
        sys.exit(f"git {' '.join(args)} falló:\n{r.stderr.strip()}")
    return r.stdout.strip()


def head_of(path):
    if not (path / ".git").exists():
        return None
    r = subprocess.run(["git", "rev-parse", "HEAD"], cwd=path, capture_output=True, text=True)
    return r.stdout.strip() if r.returncode == 0 else None


def stats(path):
    files = size = 0
    for root, dirs, names in os.walk(path):
        if ".git" in dirs:
            dirs.remove(".git")
        for n in names:
            files += 1
            try:
                size += os.path.getsize(os.path.join(root, n))
            except OSError:
                pass
    return files, size


def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("--check", action="store_true", help="solo verificar el commit, sin descargar")
    a = ap.parse_args()

    c = load_corpus()
    dest = BENCH / c["dir"]
    sha = c["commit"]
    current = head_of(dest)

    if current == sha:
        status = git(["status", "--porcelain"], cwd=dest)
        files, size = stats(dest)
        print(f"{c['name']} ya está en {sha[:12]} ({c['tag']}): {files} archivos, {size / 1e6:.1f} MB")
        if status:
            print("aviso: hay cambios locales en el corpus; `git -C bench/archive/%s checkout -- .` los descarta" % c["dir"])
        return 0
    if a.check:
        print(f"{c['name']}: falta o está en otro commit ({current or 'sin descargar'}); esperado {sha}")
        return 1
    if dest.exists() and any(dest.iterdir()) and current is None:
        sys.exit(f"{dest.name}/ existe y no es un repo git; borrala y volvé a correr")

    dest.mkdir(exist_ok=True)
    if current is None:
        git(["init", "-q"], cwd=dest)
        git(["remote", "add", "origin", c["repo"]], cwd=dest)
    # sin conversión de fin de línea: los números de línea y los bytes son los mismos en todo sistema
    git(["config", "core.autocrlf", "false"], cwd=dest)
    print(f"descargando {c['repo']} @ {sha[:12]} ({c['tag']}) en bench/archive/{c['dir']} ...", flush=True)
    git(["fetch", "-q", "--depth", "1", "origin", sha], cwd=dest)
    git(["checkout", "-q", "--force", "--detach", "FETCH_HEAD"], cwd=dest)
    got = head_of(dest)
    if got != sha:
        sys.exit(f"commit inesperado: {got} (esperado {sha})")
    files, size = stats(dest)
    print(f"listo: {sha[:12]}, {files} archivos, {size / 1e6:.1f} MB")
    return 0


if __name__ == "__main__":
    sys.exit(main())
