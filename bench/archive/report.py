#!/usr/bin/env python3
"""Resume uno o más CSV de resultados: una tabla por agente y modelo, con una fila por variante.

  python bench/archive/report.py bench/archive/results/*.csv               # Markdown en la salida
  python bench/archive/report.py bench/archive/results/*.csv --per-question
  python bench/archive/report.py "bench/archive/results/2*.csv" --csv bench/archive/results/summary.csv   # tabla central

Columnas: correctas (ok, ok~ y ok* sobre las calificadas; partial y review aparte), medianas de tokens de
entrada, salida y caché, costo, tiempo, turnos, llamadas a herramientas y a Unicorn.
Las preguntas web (no reproducibles) van en una tabla aparte. Cada variante se compara con
la nativa del mismo agente y modelo: no es una carrera entre agentes.
"""
import argparse
import csv
import glob
import statistics
import sys
from collections import defaultdict
from pathlib import Path

VARIANTS = ["native", "mixed", "unicorn"]
METRICS = [("tokens_in", "tok in"), ("tokens_out", "tok out"), ("tokens_cache", "tok caché"),
           ("cost_usd", "costo USD"), ("duration_s", "tiempo s"), ("turns", "turnos"),
           ("tool_calls", "herram."), ("unicorn_calls", "unicorn")]

for stream in (sys.stdout, sys.stderr):
    if hasattr(stream, "reconfigure"):
        stream.reconfigure(errors="replace")


def num(v):
    try:
        return float(v)
    except (TypeError, ValueError):
        return None


def median(rows, col):
    vals = [x for x in (num(r.get(col)) for r in rows) if x is not None]
    if not vals:
        return "—"
    m = statistics.median(vals)
    if col == "cost_usd":
        return f"{m:.4f}"
    return f"{m:.1f}" if col == "duration_s" else f"{m:.0f}"


def score(rows):
    g = [r.get("grade", "").rstrip("*~") for r in rows]
    graded = [x for x in g if x in ("ok", "partial", "fail")]
    s = f"{g.count('ok')}/{len(graded)}" if graded else "—"
    extra = []
    if g.count("partial"):
        extra.append(f"{g.count('partial')} parc.")
    if g.count("review"):
        extra.append(f"{g.count('review')} rev.")
    if g.count(""):
        extra.append(f"{g.count('')} sin nota")
    return s + (f" ({', '.join(extra)})" if extra else "")


def table(rows, title):
    out = [f"#### {title}", "",
           "| variante | n | correctas | " + " | ".join(h for _, h in METRICS) + " |",
           "|---|---|---|" + "---|" * len(METRICS)]
    for v in VARIANTS:
        vr = [r for r in rows if r["variant"] == v]
        if vr:
            out.append(f"| {v} | {len(vr)} | {score(vr)} | " + " | ".join(median(vr, c) for c, _ in METRICS) + " |")
    return out + [""]


def per_question(rows):
    out = ["| pregunta | " + " | ".join(VARIANTS) + " |", "|---|" + "---|" * len(VARIANTS)]
    by_q = defaultdict(list)
    for r in rows:
        by_q[r["question"]].append(r)
    for q in sorted(by_q):
        cells = []
        for v in VARIANTS:
            vr = [r for r in by_q[q] if r["variant"] == v]
            cells.append(f"{score(vr)} · {median(vr, 'tokens_in')} tok · {median(vr, 'duration_s')} s" if vr else "—")
        out.append(f"| {q} ({by_q[q][0]['category']}) | " + " | ".join(cells) + " |")
    return out + [""]


def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("csv", nargs="+")
    ap.add_argument("--per-question", action="store_true", help="agregar la tabla por pregunta")
    ap.add_argument("--csv", dest="summary_csv", help="escribir también la tabla central: una fila por agente, modelo, tipo y variante")
    a = ap.parse_args()
    rows = []
    for pattern in a.csv:
        for path in sorted(glob.glob(pattern)) or [pattern]:
            with open(path, encoding="utf-8", newline="") as f:
                rows.extend(csv.DictReader(f))
    if not rows:
        sys.exit("sin filas")
    groups = defaultdict(list)
    for r in rows:
        groups[(r["agent"], r["model"])].append(r)
    out = ["# Resultados", "",
           "Medianas por corrida. Correctas = ok / calificadas. Cada variante se lee contra la nativa del mismo agente y modelo.", ""]
    for (agent, model), gr in sorted(groups.items()):
        first = gr[0]
        out += [f"### {agent} · {model}", "",
                f"{first.get('agent_version', '')} · unicorn {first.get('unicorn_version', '')} · corpus {first.get('corpus_commit', '')} · "
                f"{len({r['machine'] for r in gr})} máquina(s) · {len({r['date'] for r in gr})} fecha(s)", ""]
        code = [r for r in gr if r.get("reproducible", "true") == "true"]
        web = [r for r in gr if r.get("reproducible", "true") != "true"]
        if code:
            out += table(code, "Código (reproducibles)")
            if a.per_question:
                out += per_question(code)
        if web:
            out += table(web, "Web (no reproducibles)")
    print("\n".join(out))
    if a.summary_csv:
        write_summary(groups, a.summary_csv)
    return 0


def write_summary(groups, path):
    """Tabla central: una fila por agente, modelo, tipo de pregunta y variante."""
    cols = ["agent", "model", "agent_version", "unicorn_version", "corpus_commit", "kind", "variant", "rows",
            "correct", "graded", "partial", "review", "machines", "dates"] + [c for c, _ in METRICS]
    with open(path, "w", encoding="utf-8", newline="") as f:
        w = csv.writer(f)
        w.writerow(cols)
        for (agent, model), gr in sorted(groups.items()):
            for kind, subset in (("code", [r for r in gr if r.get("reproducible", "true") == "true"]),
                                 ("web", [r for r in gr if r.get("reproducible", "true") != "true"])):
                for v in VARIANTS:
                    vr = [r for r in subset if r["variant"] == v]
                    if not vr:
                        continue
                    g = [r.get("grade", "").rstrip("*~") for r in vr]
                    w.writerow([agent, model, vr[0].get("agent_version", ""), vr[0].get("unicorn_version", ""),
                                vr[0].get("corpus_commit", ""), kind, v, len(vr), g.count("ok"),
                                sum(x in ("ok", "partial", "fail") for x in g), g.count("partial"), g.count("review"),
                                len({r["machine"] for r in vr}), len({r["date"] for r in vr})]
                               + [median(vr, c).replace("—", "") for c, _ in METRICS])
    print(f"\ntabla central: {path}", file=sys.stderr)


if __name__ == "__main__":
    sys.exit(main())
