"""Medición de unicorn-multilingue: mismas consultas en varios idiomas antes y después de cada cambio.

    python bench/archive/multilingue/run.py --label base [--unicorn RUTA]

Corpus: bench/work/multilingue (fetch.py y fixtures/). Por consulta local (`unicorn rg --words`)
anota el puesto del archivo de la evidencia, en qué carácter de la salida aparece su línea y si un archivo que no debe salir primero
salió primero; por página (`unicorn admin page`), los hechos presentes. Resume por idioma y
tipo (kw = palabras clave, nl = pregunta natural). unicorn busca los modelos junto a su carpeta
`bin/`: un binario fuera de una carpeta `bin` mide el motor léxico solo; la línea SEMANTIC de
`admin status` queda anotada. Además anota el tamaño de los tokens del
índice y el tiempo de `unicorn admin index`.
Escribe bench/archive/multilingue/results/<label>.local.json (no se versiona) y una tabla Markdown.
"""
import argparse
import json
import os
import shutil
import sqlite3
import statistics
import subprocess
import sys
import time
from collections import defaultdict
from pathlib import Path

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent / "blink"))
from run import BLOCK, LINE  # noqa: E402  (mismo formato de salida que bench/archive/blink)

CORPUS = HERE.parent.parent / "work" / "multilingue"
HOME = Path.home() / ".unicorn"


def run(cmd):
    env = dict(os.environ, UNICORN_STATS="0")
    start = time.perf_counter()
    r = subprocess.run(cmd, cwd=CORPUS, env=env, capture_output=True, text=True, encoding="utf-8")
    return r.stdout + r.stderr, round((time.perf_counter() - start) * 1000)


def line_of(path, text):
    for i, line in enumerate((CORPUS / path).read_text(encoding="utf-8").split("\n"), 1):
        if text in line:
            return i
    raise SystemExit(f"evidencia no encontrada: {path}: {text}")


# lo que el agente lee primero: el mismo tope que el primer acierto (unicorn-first-hit)
FIRST_CHARS = 1000


def ranks(output, path, line):
    """Puesto del archivo de la evidencia, en qué carácter de la salida aparece su línea y el
    primer archivo. Con un solo archivo las líneas salen en el orden del documento: por eso se
    mide la posición en caracteres y no el puesto de la línea."""
    files, file_rank, at, offset = [], None, None, 0
    for text in output.splitlines(keepends=True):
        m = BLOCK.match(text) or (LINE.match(text) if not text.startswith("--") else None)
        if m:
            p = m[1].replace("\\", "/").removeprefix("./")
            s = int(m[2])
            e = int(m[3]) if m.re is BLOCK else s
            if p not in files:
                files.append(p)
            if p == path:
                file_rank = file_rank or files.index(p) + 1
                if s <= line <= e and at is None:
                    at = offset
        offset += len(text)
    return file_rank, at, (files[0] if files else None)


def local(unicorn, q):
    ev = q["evidence"]
    line = line_of(ev["path"], ev["text"])
    folder = ev["path"].split("/")[0]
    cmd = [unicorn, "rg", "--words", q["words"], folder]
    out, _ = run(cmd)
    _, ms = run(cmd)
    file_rank, at, first = ranks(out, ev["path"], line)
    bad = q.get("not_first", {}).get("path")
    return {
        "id": q["id"], "lang": q["lang"], "kind": q["kind"], "file_rank": file_rank,
        "evidence_at": at, "wrong_first": bool(bad and first == bad), "chars": len(out),
        "warm_ms": ms, "output": out,
    }


def page(unicorn, q):
    cmd = [unicorn, "admin", "page", str(CORPUS / q["file"]), q["question"], "--url", q["url"]]
    out, _ = run(cmd)
    _, ms = run(cmd)
    present = [f for f in q["facts"] if f.lower() in out.lower()]
    return {
        "id": q["id"], "lang": q["lang"], "facts": len(present), "of": len(q["facts"]),
        "chars": len(out), "warm_ms": ms, "output": out,
    }


def index_cost(unicorn):
    db_dir = CORPUS / ".unicorn"
    shutil.rmtree(db_dir, ignore_errors=True)
    _, ms = run([unicorn, "admin", "index"])
    tokens = 0
    db = db_dir / "index.db"
    if db.exists():
        con = sqlite3.connect(db)
        tokens = con.execute("SELECT COALESCE(SUM(LENGTH(CAST(line_tokens AS BLOB))), 0) FROM files").fetchone()[0]
        con.close()
    status, _ = run([unicorn, "admin", "status"])
    semantic = next((l for l in status.splitlines() if l.startswith("SEMANTIC:")), "")
    return {"index_ms": ms, "line_tokens_bytes": tokens, "binary_bytes": os.path.getsize(unicorn),
            "semantic": "missing" not in semantic}


def summary(results, pages):
    groups = defaultdict(list)
    for r in results:
        groups[(r["lang"], r["kind"])].append(r)
    rows = ["| idioma | tipo | archivo 1.º | evidencia ≤1000 car. | evidencia en la salida | falso primero | caracteres | ms |", "|---|---|---|---|---|---|---|---|"]
    for (lang, kind), rs in groups.items():
        n = len(rs)
        f1 = sum(1 for r in rs if r["file_rank"] == 1)
        early = sum(1 for r in rs if r["evidence_at"] is not None and r["evidence_at"] < FIRST_CHARS)
        present = sum(1 for r in rs if r["evidence_at"] is not None)
        wrong = sum(1 for r in rs if r["wrong_first"])
        chars = round(statistics.mean(r["chars"] for r in rs))
        ms = round(statistics.median(r["warm_ms"] for r in rs))
        rows.append(f"| {lang} | {kind} | {f1}/{n} | {early}/{n} | {present}/{n} | {wrong} | {chars} | {ms} |")
    rows += ["", "| página | hechos | caracteres | ms |", "|---|---|---|---|"]
    for p in pages:
        rows.append(f"| {p['id']} | {p['facts']}/{p['of']} | {p['chars']} | {p['warm_ms']} |")
    return "\n".join(rows)


def main():
    sys.stdout.reconfigure(encoding="utf-8")
    ap = argparse.ArgumentParser()
    ap.add_argument("--label", required=True)
    ap.add_argument("--unicorn", default=str(HOME / "bin" / ("unicorn.exe" if os.name == "nt" else "unicorn")))
    a = ap.parse_args()
    unicorn = str(Path(a.unicorn).resolve())
    spec = json.loads((HERE / "queries.json").read_text(encoding="utf-8"))
    # los casos difíciles se copian al corpus: así el corpus es uno solo
    shutil.copytree(HERE / "fixtures", CORPUS / "fixtures", dirs_exist_ok=True)
    cost = index_cost(unicorn)
    results = [local(unicorn, q) for q in spec["local"]]
    pages = [page(unicorn, q) for q in spec["pages"]]
    out = HERE / "results"
    out.mkdir(exist_ok=True)
    data = {"label": a.label, "cost": cost, "local": results, "pages": pages}
    (out / f"{a.label}.local.json").write_text(json.dumps(data, ensure_ascii=False, indent=1), encoding="utf-8")
    print(f"costo: {cost}")
    print(summary(results, pages))


if __name__ == "__main__":
    main()
