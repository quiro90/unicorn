"""¿Las líneas decisivas quedan visibles en lo que Unicorn entrega?

Experimento A (sin agente), por estilo de consulta:
  python -I -X utf8 bench/archive/dev/visible.py run <unicorn.exe> <consultas.json>
      [--set dev|reserved|all] [--style natural|code|regex|all] [--csv <salida.csv>] [-- args de search]

Logs del envoltorio de agentes (experimento B), un log por agente (`q02-...log`):
  python -I -X utf8 bench/archive/dev/visible.py logs <consultas.json> <log>...

Cada consulta lleva `styles` ({natural, code, regex}) y `decisive` ([{path, lines:[a,b]}]). Cada
rango decisivo se clasifica sobre el render compact:
- `visible`: todas sus líneas aparecen numeradas en la salida;
- `cut`: el fragmento que lo contiene trae contenido, pero no esas líneas;
- `ref`: el fragmento llegó sin contenido;
- `absent`: ningún fragmento entregado lo contiene.
Además: tokens estimados (chars/4, para comparar entre versiones), líneas de contenido entregadas
por decisiva visible, términos con ✓ en COVERAGE que no están en ninguna línea visible y, si hay
`TRY:`, cuáles de esos nombres, buscados solos, traen una decisiva visible. El entorno (UNICORN_HOME,
UNICORN_INDEX_DIR) lo fija quien llama.
"""
import csv
import json
import os
import re
import subprocess
import sys

HEAD = re.compile(r"^\[(\d+)\] (.+?):(\d+)-(\d+)(?: |$)")
NUMBERED = re.compile(r"^(\d+)(?: (.*))?$")
STATES = ["visible", "cut", "ref", "absent"]


def fragments(out):
    """[(path, start, end, {línea: texto}, [cabecera, sig y esquema])] del render compact."""
    frags, cur = [], None
    for line in out.splitlines():
        h = HEAD.match(line)
        if h:
            # de la cabecera solo cuenta el símbolo: ni la ruta ni la lista `[términos]`
            symbol = re.sub(r"\[[^\]]*\]", "", line[h.end() :])
            cur = (h.group(2), int(h.group(3)), int(h.group(4)), {}, [symbol])
            frags.append(cur)
            continue
        n = NUMBERED.match(line)
        if cur and n:
            cur[3][int(n.group(1))] = n.group(2) or ""
        elif cur and line.startswith(("sig:", "members:", "  ", "…", "defs:")):
            cur[4].append(line)
        else:
            cur = None
    return frags


def classify(frags, rng):
    path, (a, b) = rng["path"], rng["lines"]
    best = "absent"
    for p, s, e, shown, _ in frags:
        if p != path or e < a or s > b:
            continue
        if all(x in shown for x in range(a, b + 1)):
            return "visible"
        state = "cut" if shown else "ref"
        best = min(best, state, key=STATES.index)
    return best


def coverage_not_visible(out, frags):
    m = re.search(r"^COVERAGE: (.*)$", out, re.M)
    if not m:
        return []
    shown = [t for f in frags for t in f[3].values()] + [t for f in frags for t in f[4]]
    visible = "\n".join(shown).lower()
    misses = []
    for part in m.group(1).split(" · "):
        term, _, mark = part.rpartition(" ")
        if mark.startswith("✓") and term.lower() not in visible:
            misses.append(term)
    return misses


def measure(out, q):
    frags = fragments(out)
    states = [classify(frags, r) for r in q["decisive"]]
    lines = sum(len(f[3]) for f in frags)
    vis = states.count("visible")
    return {
        "est_tokens": -(-len(out) // 4),
        "chars": len(out),
        "decisive": states,
        "lines": lines,
        "lines_per_visible": round(lines / vis, 1) if vis else None,
        "cov_not_visible": coverage_not_visible(out, frags),
        "status": (re.search(r"^STATUS: (\S+)", out, re.M) or [None, "?"])[1],
    }


def search(args, root):
    return subprocess.run(args, cwd=root, capture_output=True, text=True, encoding="utf-8").stdout


def cmd_run(argv):
    extra = []
    if "--" in argv:
        i = argv.index("--")
        argv, extra = argv[:i], argv[i + 1 :]
    exe, qfile, opts = argv[0], argv[1], dict(zip(argv[2::2], argv[3::2]))
    spec = json.load(open(qfile, encoding="utf-8"))
    which, style = opts.get("--set", "all"), opts.get("--style", "all")
    styles = ["natural", "code", "regex"] if style == "all" else [style]
    rows = []
    for q in spec["queries"]:
        if which != "all" and q.get("set") != which:
            continue
        for st in styles:
            args = [exe, "search", q["styles"][st], "--fresh", *extra]
            if st == "regex":
                args += ["--mode", "regex"]
            out = search(args, spec["root"])
            row = {"id": q["id"], "set": q.get("set"), "style": st, **measure(out, q)}
            # `TRY:` sugerido: ¿alguno de esos nombres, buscado solo, trae una decisiva visible?
            tried = re.search(r"^TRY: (.*)$", out, re.M)
            row["try"] = tried.group(1).split(", ") if tried else []
            row["try_hits"] = [
                name for name in row["try"]
                if "visible" in measure(search([exe, "search", name, "--fresh", *extra], spec["root"]), q)["decisive"]
            ]
            rows.append(row)
    for r in rows:
        print(
            f"{r['id']:<16} {r['style']:<8} {r['status']:<15} ~{r['est_tokens']:>5} tok "
            f"lines={r['lines']:>4} per-vis={r['lines_per_visible']!s:>5}  "
            f"decisive={','.join(r['decisive']):<24} cov-not-visible={r['cov_not_visible']}"
            + (f" try={r['try']} hits={r['try_hits']}" if r["try"] else "")
        )
    for st in styles:
        sub = [r for r in rows if r["style"] == st]
        vis = sum(d == "visible" for r in sub for d in r["decisive"])
        tot = sum(len(r["decisive"]) for r in sub)
        cov = sum(len(r["cov_not_visible"]) for r in sub)
        tok = sum(r["est_tokens"] for r in sub) / max(1, len(sub))
        tried = [r for r in sub if r["try"]]
        useful = sum(1 for r in tried if r["try_hits"])
        print(f"TOTAL {st:<8} decisive visible {vis}/{tot}; cov-not-visible {cov}; mean ~{tok:.0f} tok; TRY useful {useful}/{len(tried)}")
    if "--csv" in opts:
        with open(opts["--csv"], "w", newline="", encoding="utf-8") as fh:
            w = csv.writer(fh)
            w.writerow(["id", "set", "style", "status", "est_tokens", "chars", "lines", "lines_per_visible", "decisive", "cov_not_visible", "try", "try_useful"])
            for r in rows:
                w.writerow([r["id"], r["set"], r["style"], r["status"], r["est_tokens"], r["chars"], r["lines"],
                            r["lines_per_visible"] or "", "|".join(r["decisive"]), len(r["cov_not_visible"]),
                            len(r["try"]), len(r["try_hits"])])


def cmd_logs(argv):
    spec = {q["id"][:3]: q for q in json.load(open(argv[0], encoding="utf-8"))["queries"]}
    for log in argv[1:]:
        q = spec[os.path.basename(log)[:3]]
        text = open(log, encoding="utf-8", errors="replace").read()
        calls = re.findall(r"^=== CALL ms=(\d+) rc=\d+ args=(.*?)\n(.*?)^=== END$", text, re.M | re.S)
        if not calls:
            print(f"{os.path.basename(log)}: sin llamadas")
            continue
        per_call = [measure(out, q)["decisive"] for _, _, out in calls]
        anywhere = [min((c[i] for c in per_call), key=STATES.index) for i in range(len(q["decisive"]))]
        total = sum(len(out) for _, _, out in calls)
        print(
            f"{os.path.basename(log):<20} calls={len(calls)} first~{-(-len(calls[0][2]) // 4)} "
            f"total~{-(-total // 4)} tok ms={sum(int(ms) for ms, _, _ in calls)} "
            f"first={','.join(per_call[0])} any={','.join(anywhere)} | {calls[0][1][:70]}"
        )


if __name__ == "__main__":
    {"run": cmd_run, "logs": cmd_logs}[sys.argv[1]](sys.argv[2:])
