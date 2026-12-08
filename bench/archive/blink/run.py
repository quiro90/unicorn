"""Medición liviana de unicorn-blink: mismas preguntas antes y después de cada cambio.

    python bench/archive/blink/run.py --label base [--unicorn RUTA]

Por consulta anota: posición de la evidencia en la salida, caracteres, tiempo en frío (sin
caché de vectores) y en caliente, y la similitud (mínimo, mediana, máximo y la de la evidencia)
con `unicorn admin similar`. Escribe bench/archive/blink/results/<label>.local.json (no se versiona: trae texto de las páginas) y una tabla Markdown.
No sale a la red: la web usa las páginas guardadas con `unicorn admin page`.
"""
import argparse
import json
import os
import re
import statistics
import subprocess
import time
from pathlib import Path

HERE = Path(__file__).resolve().parent
BENCH = HERE.parent
HOME = Path.home() / ".unicorn"


def run(cmd, cwd):
    env = dict(os.environ, UNICORN_STATS="0")
    start = time.perf_counter()
    out = subprocess.run(cmd, cwd=cwd, env=env, capture_output=True, text=True, encoding="utf-8")
    ms = (time.perf_counter() - start) * 1000
    return out.stdout + out.stderr, round(ms)


def clear_vector_caches(corpus):
    for p in [corpus / ".unicorn" / "semantic.db", HOME / "tmp" / "semantic.db"]:
        if p.exists():
            p.unlink()


BLOCK = re.compile(r"^\[\d+\] (.+?):(\d+)-(\d+)")
LINE = re.compile(r"^(.+?):(\d+):")


def entries(output):
    """Rutas y rangos en el orden de la salida (bloques y líneas sueltas)."""
    found = []
    for line in output.splitlines():
        m = BLOCK.match(line)
        if m:
            found.append((m[1], int(m[2]), int(m[3])))
            continue
        m = LINE.match(line)
        if m and not line.startswith("--"):
            found.append((m[1], int(m[2]), int(m[2])))
    return found


def evidence_rank(output, ev):
    path, (a, b) = ev["path"], ev["lines"]
    files, rank, hit = [], None, None
    for i, (p, s, e) in enumerate(entries(output)):
        p = p.replace("\\", "/")
        if p not in files:
            files.append(p)
        if p == path:
            rank = rank or files.index(p) + 1
            if s <= b and a <= e and hit is None:
                hit = i + 1
    return rank, hit


def similarity(unicorn, query, cwd, ev_label=None, page=None, path="."):
    cmd = [unicorn, "admin", "similar", query, path]
    if page:
        cmd += ["--page", str(page)]
    out, _ = run(cmd, cwd)
    rows = []
    for line in out.splitlines():
        parts = line.split("\t")
        if len(parts) >= 2:
            try:
                rows.append((float(parts[0]), parts[-1]))
            except ValueError:
                pass
    if not rows:
        return {"error": out.strip()[:200]}
    sims = [s for s, _ in rows]
    res = {"n": len(sims), "max": round(max(sims), 3), "median": round(statistics.median(sims), 3), "min": round(min(sims), 3)}
    if ev_label:
        path, (a, b) = ev_label
        for i, (s, label) in enumerate(rows):
            m = re.match(r"(.+):(\d+)-(\d+)$", label)
            if m and m[1].replace("\\", "/").removeprefix("./") == path and int(m[2]) <= b and a <= int(m[3]):
                res["evidence"] = round(s, 3)
                res["evidence_rank"] = i + 1
                break
    if page:
        res["top"] = [label[:70] for _, label in rows[:3]]
    return res


def local(unicorn, corpus, q):
    clear_vector_caches(corpus)
    # rg no entra a carpetas ocultas (.litespec): la prosa nombra su carpeta, como haría la IA
    cmd = [unicorn, "rg", "--words", q["words"]] + ([q["path"]] if "path" in q else [])
    out, cold = run(cmd, corpus)
    out2, warm = run(cmd, corpus)
    rank, hit = evidence_rank(out, q["evidence"])
    ev = q["evidence"]
    return {
        "id": q["id"], "file_rank": rank, "hit_rank": hit, "chars": len(out),
        "cold_ms": cold, "warm_ms": warm, "same": out == out2,
        "sim": similarity(unicorn, q["words"], corpus, (ev["path"], ev["lines"]), path=q.get("path", ".")),
        "output": out,
    }


def web(unicorn, q):
    page = HERE / q["file"]
    if not page.exists():
        return {"id": q["id"], "error": f"falta {page}"}
    clear_vector_caches(BENCH)
    cmd = [unicorn, "admin", "page", str(page), q["question"], "--url", q["url"]]
    out, cold = run(cmd, BENCH)
    _, warm = run(cmd, BENCH)
    low = out.lower()
    present = [f for f in q["facts"] if f.lower() in low]
    return {
        "id": q["id"], "facts": f"{len(present)}/{len(q['facts'])}",
        "missing": [f for f in q["facts"] if f not in present], "chars": len(out),
        "cold_ms": cold, "warm_ms": warm,
        "sim": similarity(unicorn, q["question"], BENCH, page=page),
        "output": out,
    }


def table(results):
    rows = ["| id | evidencia (archivo / bloque) | hechos | caracteres | frío ms | caliente ms | sim máx / mediana / evidencia (puesto) |", "|---|---|---|---|---|---|---|"]
    for r in results:
        s = r.get("sim", {})
        sim = "—" if "error" in s else f"{s.get('max')} / {s.get('median')} / {s.get('evidence', '—')} ({s.get('evidence_rank', '—')})"
        ev = f"{r.get('file_rank') or '✗'} / {r.get('hit_rank') or '✗'}" if "file_rank" in r else "—"
        rows.append(f"| {r['id']} | {ev} | {r.get('facts', '—')} | {r.get('chars', '—')} | {r.get('cold_ms', '—')} | {r.get('warm_ms', '—')} | {sim} |")
    return "\n".join(rows)


def main():
    import sys
    sys.stdout.reconfigure(encoding="utf-8")
    ap = argparse.ArgumentParser()
    ap.add_argument("--label", required=True)
    ap.add_argument("--unicorn", default=str(HOME / "bin" / ("unicorn.exe" if os.name == "nt" else "unicorn")))
    a = ap.parse_args()
    spec = json.loads((HERE / "queries.json").read_text(encoding="utf-8"))
    corpus = (BENCH / spec["corpus"]).resolve()
    results = [local(a.unicorn, corpus, q) for q in spec["code"] + spec["prose"]]
    results += [web(a.unicorn, q) for q in spec["web"]]
    out = HERE / "results"
    out.mkdir(exist_ok=True)
    (out / f"{a.label}.local.json").write_text(json.dumps(results, ensure_ascii=False, indent=1), encoding="utf-8")
    print(table(results))


if __name__ == "__main__":
    main()
