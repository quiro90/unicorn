#!/usr/bin/env python3
"""Califica las respuestas de un CSV de resultados contra questions.json.

  python bench/archive/grade.py bench/archive/results/<archivo>.csv            # califica las filas sin nota
  python bench/archive/grade.py bench/archive/results/<archivo>.csv --all      # vuelve a calificar todas (no toca las manuales)
  python bench/archive/grade.py bench/archive/results/<archivo>.csv --review   # decide a mano las filas en `review`
  python bench/archive/grade.py --test                                 # pruebas del corrector

Notas (columna grade): ok, ok~, partial, fail, review. Las decididas a mano quedan como
`ok*`, `partial*` o `fail*` y no se recalculan. ok = 1 para ok y ok~.
Reglas por respuesta:
- cada hecho cuenta si aparece alguna de sus alternativas (`match`), sin mayúsculas y
  con separadores normalizados; `re:` es una expresión regular;
- ok: hechos >= min_ok (por defecto, todos) y, si la pregunta tiene evidencia con líneas,
  al menos una cita archivo:línea dentro de esos rangos (±10 líneas); sin cita baja a partial;
- partial: al menos la mitad de los hechos; fail: menos;
- review: aparece una trampa o la respuesta está vacía.
Reglas entre las variantes de la misma pregunta y corrida:
- web (no reproducible; los datos cambian con el tiempo): si las variantes coinciden en el
  dato clave (`consensus`) o, sin él, todas dan ok, la nota es ok~ (consenso); si no, review.
  Lo fijado en questions.json es una referencia con fecha: si cambió, no es falla;
- código (corpus fijo): si unas variantes dan ok y otras no, las otras quedan con
  `discrepancia` en grade_note y --review las muestra para confirmarlas a mano.
"""
import argparse
import csv
import json
import re
import sys
from pathlib import Path

BENCH = Path(__file__).resolve().parent
SLACK = 10

for stream in (sys.stdout, sys.stderr):
    if hasattr(stream, "reconfigure"):
        stream.reconfigure(errors="replace")


def norm(s):
    s = (s or "").lower().replace("\\", "/")
    s = re.sub(r"[`*_\"'“”‘’]", " ", s)
    return re.sub(r"\s+", " ", s)


def has(answer_raw, alt):
    if alt.startswith("re:"):
        return re.search(alt[3:], answer_raw, re.I) is not None
    a = norm(alt).strip()
    return a in norm(answer_raw) or a.replace(" ", "") in norm(answer_raw).replace(" ", "")


def fact_hit(answer, fact):
    return any(has(answer, alt) for alt in fact.get("match", []))


CITE = re.compile(r"([A-Za-z0-9_./\\-]+\.[A-Za-z0-9]+)(?::|#L| line |, línea |:L)(\d+)")


def citations(answer):
    return [(p.replace("\\", "/").lstrip("./"), int(n)) for p, n in CITE.findall(answer or "")]


def cites_evidence(answer, evidence):
    ranges = [e for e in evidence if "lines" in e and "path" in e]
    if not ranges:
        return True
    for path, line in citations(answer):
        for e in ranges:
            ep = e["path"]
            if (path.endswith(ep) or ep.endswith(path)) and e["lines"][0] - SLACK <= line <= e["lines"][1] + SLACK:
                return True
    return False


def grade(answer, q):
    """Nota de una respuesta sola: (nota, detalle). Las web se resuelven después en grade_group."""
    if not (answer or "").strip():
        return "review", "respuesta vacía"
    facts = q.get("facts", [])
    n = sum(fact_hit(answer, f) for f in facts)
    need = q.get("min_ok", len(facts))
    traps = [t["trap"] for t in q.get("traps", []) if t.get("match") and any(has(answer, m) for m in t["match"])]
    cited = cites_evidence(answer, q.get("evidence", []))
    if n >= need:
        g = "ok" if cited else "partial"
    elif n * 2 >= len(facts) and n > 0:
        g = "partial"
    else:
        g = "fail"
    detail = f"hechos {n}/{len(facts)} (mín {need}), cita {'sí' if cited else 'no'}"
    if traps:
        return "review", detail + f"; trampa: {traps[0]}"
    return g, detail


def consensus_values(answer, pattern):
    vals = set()
    for m in re.finditer(pattern, answer or "", re.I):
        vals.add((m.group(1) if m.groups() else m.group(0)).lower())
    return vals


def grade_group(items, q):
    """items: [(variante, respuesta, nota, detalle)] de la misma pregunta y corrida.
    Devuelve {variante: (nota, detalle)} con las reglas de grupo:
    - web (no reproducible): consenso entre variantes -> ok~; si no coinciden -> review;
    - código: si unas variantes dan ok y otras no, las que no quedan marcadas como discrepancia."""
    out = {v: (g, d) for v, _, g, d in items}
    if not q.get("reproducible", True):
        if len(items) < 2:
            return {v: ("review", d + "; web sin otras variantes para comparar") for v, _, g, d in items}
        pattern = q.get("consensus")
        if pattern:
            vals = {v: consensus_values(a, pattern) for v, a, _, _ in items}
            common = set.intersection(*vals.values()) if all(vals.values()) else set()
            shown = " · ".join(f"{v}={','.join(sorted(s)) or '—'}" for v, s in vals.items())
            agree = bool(common)
        else:
            shown = " · ".join(f"{v}={g}" for v, _, g, _ in items)
            agree = all(g == "ok" for _, _, g, _ in items)
        for v, _, g, d in items:
            if g == "review":
                out[v] = (g, d + f"; variantes: {shown}")
            elif agree:
                out[v] = ("ok~", d + f"; consenso {len(items)}/{len(items)}: {shown}")
            else:
                out[v] = ("review", d + f"; sin consenso: {shown}")
        return out
    oks = [v for v, _, g, _ in items if g == "ok"]
    if oks and len(oks) < len(items):
        for v, _, g, d in items:
            if g != "ok":
                out[v] = (g, d + f"; discrepancia: {','.join(oks)}=ok")
    return out


def load_questions(path):
    with open(path, encoding="utf-8") as f:
        return {q["id"]: q for q in json.load(f)["questions"]}


def read_answer(row, csv_path):
    p = row.get("answer_file", "")
    for base in (BENCH, csv_path.parent):
        f = base / p
        if p and f.exists():
            return f.read_text(encoding="utf-8", errors="replace")
    return ""


def ask_review(row, q, answer):
    print("=" * 70)
    print(f"{row['question']} [{row['variant']} r{row['run']}] {q['question']}")
    print("Hechos:", "; ".join(fa["fact"] for fa in q.get("facts", [])))
    if q.get("traps"):
        print("Trampas:", "; ".join(t["trap"] for t in q["traps"]))
    print(f"Nota automática: {row.get('grade', '')} ({row.get('grade_note', '')})")
    print("-" * 70)
    print(answer.strip()[:4000])
    print("-" * 70)
    choice = ""
    while choice not in ("o", "p", "f", "s"):
        choice = input("¿ok / partial / fail / saltar (mantener)? [o/p/f/s] ").strip().lower()[:1]
    if choice != "s":
        row["grade"] = {"o": "ok", "p": "partial", "f": "fail"}[choice] + "*"
        row["ok"] = "1" if choice == "o" else "0"


def needs_review(row):
    g = row.get("grade", "")
    return g == "review" or (not g.endswith("*") and "discrepancia" in row.get("grade_note", ""))


def grade_csv(csv_path, questions, regrade=False, review=False):
    with open(csv_path, encoding="utf-8", newline="") as f:
        reader = csv.DictReader(f)
        fields = reader.fieldnames
        rows = list(reader)
    for col in ("ok", "grade", "grade_note"):
        if col not in fields:
            fields.append(col)
    groups = {}
    for row in rows:
        q = questions.get(row["question"])
        manual = row.get("grade", "").endswith("*")
        if q is None or manual or not (regrade or not row.get("grade")):
            continue
        key = tuple(row.get(k, "") for k in ("agent", "model", "machine", "date", "question", "run"))
        groups.setdefault(key, []).append(row)
    for key, grows in groups.items():
        q = questions[key[4]]
        items = []
        for row in grows:
            answer = read_answer(row, csv_path)
            g, d = grade(answer, q)
            items.append((row["variant"], answer, g, d))
        result = grade_group(items, q)
        for row in grows:
            g, d = result[row["variant"]]
            row["grade"], row["grade_note"] = g, d
            row["ok"] = "1" if g in ("ok", "ok~") else ("" if g == "review" else "0")
    if review:
        for row in rows:
            q = questions.get(row["question"])
            if q is not None and needs_review(row):
                ask_review(row, q, read_answer(row, csv_path))
    counts = {}
    for row in rows:
        counts[row.get("grade", "")] = counts.get(row.get("grade", ""), 0) + 1
    with open(csv_path, "w", encoding="utf-8", newline="") as f:
        w = csv.DictWriter(f, fieldnames=fields)
        w.writeheader()
        w.writerows(rows)
    print(f"{csv_path.name}: " + ", ".join(f"{k or 'sin nota'}={v}" for k, v in sorted(counts.items())))
    pending = sum(needs_review(r) for r in rows)
    if pending:
        print(f"{pending} para revisar a mano (review o discrepancia): python bench/archive/grade.py {csv_path.as_posix()} --review")


def self_test():
    q = {
        "id": "t", "category": "value", "reproducible": True,
        "facts": [{"fact": "32", "match": ["re:\\b32\\b"]}, {"fact": "clave", "match": ["general.alignment"]}],
        "traps": [{"trap": "GGML_MEM_ALIGN", "match": ["GGML_MEM_ALIGN"]}],
        "evidence": [{"path": "ggml/include/gguf.h", "lines": [29, 46]}],
    }
    noev = {"id": "n", "category": "no-evidence", "reproducible": True,
            "facts": [{"fact": "no hay", "match": ["no hay evidencia", "no existe"]}],
            "traps": [{"trap": "inventar", "match": ["GGML_TPU"]}], "evidence": [{"path": "ggml/src"}]}
    cases = [
        (q, "RESPUESTA: 32 bytes; se cambia con `general.alignment`.\nCITAS:\n- ggml/include/gguf.h:46 — define", "ok"),
        (q, "RESPUESTA: 32 bytes, clave general.alignment (sin citas)", "partial"),
        (q, "RESPUESTA: 32 bytes.\nCITAS:\n- ggml/include/gguf.h:46", "partial"),
        (q, "RESPUESTA: 16 bytes.\nCITAS:\n- ggml/include/ggml.h:10", "fail"),
        (q, "RESPUESTA: 32, general.alignment; ojo con GGML_MEM_ALIGN\n- ggml\\include\\gguf.h:44", "review"),
        (q, "", "review"),
        (noev, "RESPUESTA: No hay evidencia de un backend para TPU.", "ok"),
        (noev, "RESPUESTA: Se activa con -DGGML_TPU=ON.", "review"),
        (noev, "RESPUESTA: Se usa el backend CUDA.", "fail"),
    ]
    web = {"id": "w", "category": "web", "reproducible": False,
           "facts": [{"fact": "tag", "match": [r"re:\bb1\d{4}\b"]}], "traps": [],
           "consensus": r"\bb1\d{4}\b", "evidence": [{"url": "https://example.org"}]}
    groups = [
        (web, [("native", "La última es b12870."), ("mixed", "Es b12870, de hoy."), ("unicorn", "b12870")], "ok~"),
        (web, [("native", "La última es b12870."), ("mixed", "Es b12864."), ("unicorn", "b12870")], "review"),
        (q, [("native", "32, general.alignment\n- ggml/include/gguf.h:46"), ("unicorn", "16 bytes")], "fail"),
    ]
    bad = 0
    for qq, answers, want in groups:
        items = [(v, a, *grade(a, qq)) for v, a in answers]
        res = grade_group(items, qq)
        got = res[answers[-1][0]]
        if got[0] != want or (qq is q and "discrepancia" not in got[1]):
            bad += 1
            print(f"FALLA grupo: esperado {want}, obtenido {got}")
    for qq, ans, want in cases:
        got, detail = grade(ans, qq)
        if got != want:
            bad += 1
            print(f"FALLA: esperado {want}, obtenido {got} ({detail}) en {ans[:60]!r}")
    total = len(cases) + len(groups)
    print(f"{total - bad}/{total} casos ok")
    return 1 if bad else 0


def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("csv", nargs="*", help="CSV de bench/archive/results/")
    ap.add_argument("--questions", default=str(BENCH / "questions.json"))
    ap.add_argument("--all", action="store_true", help="recalificar también las filas con nota automática")
    ap.add_argument("--review", action="store_true", help="decidir a mano las filas en review")
    ap.add_argument("--test", action="store_true", help="correr las pruebas del corrector")
    a = ap.parse_args()
    if a.test:
        return self_test()
    if not a.csv:
        ap.error("falta el CSV")
    questions = load_questions(a.questions)
    for c in a.csv:
        grade_csv(Path(c), questions, regrade=a.all, review=a.review)
    return 0


if __name__ == "__main__":
    sys.exit(main())
