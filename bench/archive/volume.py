"""Volumen de la salida de Unicorn por consulta, sin agentes.

Mide cuánto texto le devuelve Unicorn a un agente y si la evidencia de la pregunta queda
ubicada (una referencia `path:a-b` o una línea numerada dentro del rango de `questions.json`,
±10 líneas). No gasta cuota: corre `unicorn` directamente sobre `bench/llama.cpp`.

  python bench/archive/volume.py --extract                 # fija bench/archive/volume-queries.json desde bench/work/
  python bench/archive/volume.py --out bench/archive/vX/volume.csv # mide con el unicorn del PATH (o --unicorn)
  python bench/archive/volume.py --extract-grep            # fija bench/archive/grep-queries.json (primer Grep nativo)
  python bench/archive/volume.py --grep --out bench/archive/vX/grep.csv  # reproduce esos Grep con rg

  python bench/archive/volume.py --suite bench/archive/first-hit-unicorn.json --out X.csv [--grep]  # otro corpus

`rank` es la posición del primer resultado `[n]` que contiene la evidencia (0: no está) y
`first_hit` vale 1 si está entre los 3 primeros: la métrica de `unicorn-first-hit`.

Las consultas son la primera búsqueda de cada corrida de la variante `unicorn` de Claude
(v0.1.2), sin `--max-chars`/`--detail`/`--max-tokens`, para medir los valores por defecto.
"""
import argparse
import csv
import json
import os
import re
import shutil
import statistics
import subprocess
import sys
import uuid
from pathlib import Path

BENCH = Path(__file__).resolve().parent
QUERIES = BENCH / "volume-queries.json"
GREP_QUERIES = BENCH / "grep-queries.json"
FIRST = 3
HEAD_LIMIT = 250
DROP = {"--max-chars", "--max-tokens", "--detail", "--max-fragments", "--max-files"}
NEAR = 10


def strip_budget(args):
    out, skip = [], False
    for a in args:
        if skip:
            skip = False
            continue
        if a in DROP:
            skip = True
            continue
        if any(a.startswith(d + "=") for d in DROP):
            continue
        out.append(a)
    return out


def extract():
    rx = re.compile(r"-claude-claude-[a-z0-9-]+-(q\d+)-unicorn-r\d$")
    queries = {}
    for d in sorted((BENCH.parent / "work").iterdir()):
        m = rx.search(d.name)
        log = d / "unicorn.log"
        if not m or not log.exists():
            continue
        for line in log.read_text(encoding="utf-8").splitlines():
            try:
                args = json.loads(line)["args"]
            except (ValueError, KeyError):
                continue
            if args and args[0] == "search":
                queries.setdefault(m.group(1), [])
                args = strip_budget(args)
                if args not in queries[m.group(1)]:
                    queries[m.group(1)].append(args)
                break
    QUERIES.write_text(json.dumps(dict(sorted(queries.items())), ensure_ascii=False, indent=1) + "\n",
                       encoding="utf-8")
    print(f"{sum(map(len, queries.values()))} consultas en {len(queries)} preguntas -> {QUERIES}")


def located(out, evidence):
    """Alguna referencia `path:a-b`/`path:n` o línea numerada cae en el rango de la evidencia."""
    for ev in evidence:
        path, lines = ev["path"], ev.get("lines")
        if path not in out:
            continue
        if not lines:
            return True
        lo, hi = lines[0] - NEAR, lines[1] + NEAR
        for m in re.finditer(re.escape(path) + r":(\d+)(?:-(\d+))?", out):
            a = int(m.group(1))
            b = int(m.group(2) or a)
            if a <= hi and b >= lo:
                return True
        # líneas numeradas que siguen a una cabecera de ese archivo
        current = None
        for line in out.splitlines():
            h = re.match(r"\[\d+\] (\S+?):\d+", line)
            if h:
                current = h.group(1)
                continue
            n = re.match(r"(\d+)(?: |$)", line)
            if n and current == path and lo <= int(n.group(1)) <= hi:
                return True
    return False


def in_range(path, a, b, evidence):
    for ev in evidence:
        if path != ev["path"] and not path.startswith(ev["path"].rstrip("/") + "/"):
            continue
        lines = ev.get("lines")
        if not lines or (a <= lines[1] + NEAR and b >= lines[0] - NEAR):
            return True
    return False


def rank(out, evidence):
    """Posición (1…) del primer resultado `[n] path:a-b` que contiene la evidencia, por su
    rango o por una línea numerada suya; 0 si ninguno. En la salida de 2 niveles (v0.2.1),
    cada línea `path:línea:texto` del nivel 2 (`-- more:`, o `-- low relevance:` en la salida
    por etapas) cuenta como el resultado siguiente."""
    n, path, level2 = 0, None, False
    for line in out.splitlines():
        if line.startswith("-- more") or line.startswith("-- low relevance"):
            level2, path = True, None
            continue
        if level2:
            m2 = re.match(r"(.+?):(\d+):", line)
            if m2:
                n += 1
                if in_range(m2.group(1), int(m2.group(2)), int(m2.group(2)), evidence):
                    return n
            continue
        h = re.match(r"\[(\d+)\] (\S+?):(\d+)(?:-(\d+))?", line)
        if h:
            n, path = int(h.group(1)), h.group(2)
            a = int(h.group(3))
            if in_range(path, a, int(h.group(4) or a), evidence):
                return n
            continue
        m = re.match(r"(\d+)(?:[:-]|: |:?$)", line)
        if m and path and in_range(path, int(m.group(1)), int(m.group(1)), evidence):
            return n
    return 0


def load_suite(suite):
    """Preguntas, consultas de Unicorn, Grep, corpus e índice: llama.cpp por defecto o un `--suite`."""
    if not suite:
        questions = {q["id"]: q for q in json.loads((BENCH / "questions.json").read_text(encoding="utf-8"))["questions"]}
        commit = json.loads((BENCH / "corpus.json").read_text(encoding="utf-8"))["commit"]
        grep = json.loads(GREP_QUERIES.read_text(encoding="utf-8")) if GREP_QUERIES.exists() else {}
        return (questions, json.loads(QUERIES.read_text(encoding="utf-8")), grep, BENCH.parent / "llama.cpp",
                BENCH.parent / "work" / "index" / commit[:12])
    s = json.loads(Path(suite).read_text(encoding="utf-8"))
    questions = {q["id"]: q for q in s["questions"]}
    corpus = BENCH / s["corpus"]
    if not corpus.exists():
        sys.exit(f"falta el corpus {corpus}: {s.get('prepare', '')}")
    if BLIND:
        unicorn = {q: [blind_args(v["blind"], BLIND)] for q, v in questions.items()}
        grep = {q: [{"rg": v["blind"]["rg"]}] for q, v in questions.items()}
    else:
        unicorn = {q: v["unicorn"] for q, v in questions.items()}
        grep = {q: v["grep"] for q, v in questions.items()}
    return (questions, unicorn, grep, corpus,
            BENCH.parent / "work" / "index" / f"suite-{s['commit'][:12]}")


BLIND = None
FAMILIAR = False


def blind_args(b, form):
    """Consulta sin sesgo (`blind` del suite) en la forma pedida."""
    return {"search": ["search", b["words"]], "rg": ["rg", *b["rg"]],
            "rg-words": ["rg", *b["rg"], "--words", b["words"]],
            "words": ["rg", "--words", b["words"]]}[form]


def familiar(args):
    """Consulta vieja (`search "palabras" --regex P --path X --include G --exclude G --kind K`)
    en la superficie de v0.2.1: `rg P X -g G -g !G --words "palabras"`; sin regex, solo
    `--words`. `--kind` no tiene equivalente y se descarta. Lo demás queda igual."""
    if not args or args[0] != "search":
        return args
    words, regex, paths, globs = [], [], [], []
    rest = iter(args[1:])
    for a in rest:
        if a == "--regex":
            regex.append(next(rest))
        elif a == "--path":
            paths.append(next(rest))
        elif a == "--include":
            globs.append(next(rest))
        elif a == "--exclude":
            globs.append("!" + next(rest))
        elif a in ("--kind", "--mode", "--detail", "--max-chars", "--must", "--not", "--prefer", "--near"):
            next(rest)
        elif a.startswith("-"):
            continue
        else:
            words.append(a)
    out = ["rg", "-n"]
    for p in regex:
        out += ["-e", p]
    out += paths
    for g in globs:
        out += ["-g", g]
    if words:
        out += ["--words", " ".join(words)]
    return out


def grep_rank(out, evidence):
    """Posición (1…) del archivo, en orden de aparición, cuya línea cae en la evidencia; 0 si ninguno."""
    files = []
    for line in out.splitlines():
        m = re.match(r"(.+?)[:-](\d+)[:-]", line)
        if not m:
            continue
        if m.group(1) not in files:
            files.append(m.group(1))
        if in_range(m.group(1), int(m.group(2)), int(m.group(2)), evidence):
            return files.index(m.group(1)) + 1
    return 0


def measure(unicorn, out_csv, suite=None):
    questions, queries, _, corpus, index_dir = load_suite(suite)
    env = dict(os.environ, UNICORN_INDEX_DIR=str(index_dir))
    if not index_dir.exists():
        subprocess.run([unicorn, "admin", "index"], cwd=corpus, env=env, check=True, capture_output=True)
    rows = []
    for qid, calls in queries.items():
        for args in calls:
            if FAMILIAR:
                args = familiar(args)
            env["UNICORN_SESSION"] = uuid.uuid4().hex
            r = subprocess.run([unicorn, *args], cwd=corpus, env=env, capture_output=True,
                               text=True, encoding="utf-8", errors="replace")
            out = r.stdout
            lines = out.splitlines()
            first = next((i for i, l in enumerate(lines) if re.match(r"\[\d+\] ", l)), len(lines))
            content = sum(1 for i, l in enumerate(lines)
                          if re.match(r"\[\d+\] ", l) and i + 1 < len(lines)
                          and re.match(r"\d+( |$)|…", lines[i + 1]))
            rows.append({"question": qid, "args": " ".join(args), "rc": r.returncode, "chars": len(out),
                         "header_lines": first, "results": sum(1 for l in lines if re.match(r"\[\d+\] ", l)),
                         "with_content": content,
                         "located": int(located(out, questions[qid].get("evidence", []))),
                         "rank": (k := rank(out, questions[qid].get("evidence", []))),
                         "first_hit": int(1 <= k <= FIRST)})
    out_csv.parent.mkdir(parents=True, exist_ok=True)
    with out_csv.open("w", newline="", encoding="utf-8") as f:
        w = csv.DictWriter(f, fieldnames=list(rows[0]))
        w.writeheader()
        w.writerows(rows)
    chars = [r["chars"] for r in rows]
    by_q = {}
    for r in rows:
        by_q.setdefault(r["question"], []).append(r["located"])
    print(f"{len(rows)} consultas · caracteres: mediana {statistics.median(chars):.0f}, total {sum(chars)} · "
          f"cabecera mediana {statistics.median(r['header_lines'] for r in rows):.0f} líneas · "
          f"evidencia ubicada {sum(r['located'] for r in rows)}/{len(rows)} consultas, "
          f"{sum(1 for v in by_q.values() if any(v))}/{len(by_q)} preguntas")
    print_first_hit(rows, questions)
    print(f"-> {out_csv}")


def print_first_hit(rows, questions):
    """Primer acierto sin las preguntas sin evidencia (allí lo correcto es no encontrar)."""
    scored = [r for r in rows if questions[r["question"]]["category"] != "no-evidence"]
    hits = sum(r["first_hit"] for r in scored)
    print(f"primer acierto (top {FIRST}): {hits}/{len(scored)} = {100 * hits / max(1, len(scored)):.0f} % "
          f"(sin no-evidence) · por pregunta: "
          + " ".join(f"{q}:{sum(r['first_hit'] for r in rows if r['question'] == q)}/"
                     f"{sum(1 for r in rows if r['question'] == q)}"
                     for q in sorted({r['question'] for r in rows})))


# --- grep con los mismos patrones que usaron los agentes ---

def extract_grep():
    """Primera llamada a Grep de cada corrida native de Claude (cualquier modelo)."""
    rx = re.compile(r"-claude-claude-[a-z0-9-]+-(q\d+)-native-r\d$")
    queries = {}
    for d in sorted((BENCH.parent / "work").iterdir()):
        m = rx.search(d.name)
        raw = d / "output.raw"
        if not m or not raw.exists():
            continue
        call = None
        for line in raw.read_text(encoding="utf-8", errors="replace").splitlines():
            try:
                message = json.loads(line).get("message")
            except ValueError:
                continue
            content = message.get("content") if isinstance(message, dict) else None
            for c in content if isinstance(content, list) else []:
                if c.get("type") == "tool_use" and c.get("name") == "Grep":
                    call = c["input"]
                    break
            if call:
                break
        if call and call not in queries.setdefault(m.group(1), []):
            queries[m.group(1)].append(call)
    GREP_QUERIES.write_text(json.dumps(dict(sorted(queries.items())), ensure_ascii=False, indent=1) + "\n",
                            encoding="utf-8")
    print(f"{sum(map(len, queries.values()))} Grep en {len(queries)} preguntas -> {GREP_QUERIES}")


def rg_command():
    """`rg` del PATH, o el que trae `claude` (el mismo motor que su herramienta Grep)."""
    rg = shutil.which("rg")
    if rg:
        return [rg], {}
    claude = shutil.which("claude")
    if claude:
        return [claude], {"ARGV0": "rg"}
    sys.exit("no hay rg ni claude en el PATH")


def rg_args(call, corpus):
    """Argumentos de rg equivalentes a una llamada a la herramienta Grep de Claude Code."""
    mode = call.get("output_mode", "files_with_matches")
    args = {"content": ["-n", "-H", "--no-heading"], "count": ["-c", "-H"]}.get(mode, ["-l"])
    for k, flag in (("-A", "-A"), ("-B", "-B"), ("-C", "-C"), ("context", "-C")):
        if call.get(k) is not None and mode == "content":
            args += [flag, str(call[k])]
    if call.get("-i"):
        args.append("-i")
    if call.get("multiline"):
        args += ["-U", "--multiline-dotall"]
    if call.get("type"):
        args += ["--type", call["type"]]
    if call.get("glob"):
        args += ["--glob", call["glob"]]
    path = call.get("path") or "."
    try:
        path = Path(path).resolve().relative_to(corpus.resolve()).as_posix() or "."
    except ValueError:
        pass
    return args + ["-e", call["pattern"], path], mode


def grep_located(out, evidence):
    files = [{"path": e["path"]} for e in evidence]
    for line in out.splitlines():
        m = re.match(r"(.+?)[:-](\d+)[:-]", line)
        if m:
            if in_range(m.group(1), int(m.group(2)), int(m.group(2)), evidence):
                return True
        elif in_range(line.rsplit(":", 1)[0].strip(), 0, 10**9, files):
            return True  # solo archivos (`files_with_matches`/`count`): ubica el archivo
    return False


def measure_grep(out_csv, suite=None):
    questions, _, queries, corpus, _ = load_suite(suite)
    cmd, extra_env = rg_command()
    env = dict(os.environ, **extra_env)
    rows = []
    for qid, calls in queries.items():
        for call in calls:
            if "rg" in call:
                args, mode = [a.replace("crates/", "crates") for a in call["rg"]], "content"
            else:
                args, mode = rg_args(call, corpus)
            r = subprocess.run([*cmd, *args], cwd=corpus, env=env, capture_output=True,
                               text=True, encoding="utf-8", errors="replace")
            lines = [re.sub(r"^(?:\./)?", "", re.sub(r"^[^:]*", lambda m: m.group(0).replace("\\", "/"), l))
                     for l in r.stdout.splitlines()]
            offset = int(call.get("offset") or 0)
            lines = lines[offset:offset + int(call.get("head_limit") or HEAD_LIMIT)]
            out = "\n".join(lines) + ("\n" if lines else "")
            ok = grep_located(out, questions[qid].get("evidence", []))
            k = grep_rank(out, questions[qid].get("evidence", []))
            rows.append({"question": qid, "args": json.dumps(call, ensure_ascii=False), "rc": r.returncode,
                         "mode": mode, "chars": len(out), "lines": len(lines), "located": int(ok),
                         "rank": k, "first_hit": int(1 <= k <= FIRST)})
    out_csv.parent.mkdir(parents=True, exist_ok=True)
    with out_csv.open("w", newline="", encoding="utf-8") as f:
        w = csv.DictWriter(f, fieldnames=list(rows[0]))
        w.writeheader()
        w.writerows(rows)
    scored = [r for r in rows if questions[r["question"]]["category"] != "no-evidence"]
    by_q = {}
    for r in scored:
        by_q.setdefault(r["question"], []).append(r["located"])
    print(f"{len(rows)} Grep · caracteres: mediana {statistics.median(r['chars'] for r in rows):.0f}, "
          f"total {sum(r['chars'] for r in rows)} · evidencia {sum(r['located'] for r in scored)}/{len(scored)} "
          f"(sin no-evidence) · por pregunta: "
          + " ".join(f"{q}:{sum(v)}/{len(v)}" for q, v in sorted(by_q.items())))
    print(f"primer acierto (archivo top {FIRST}): {sum(r['first_hit'] for r in scored)}/{len(scored)}")
    print(f"-> {out_csv}")


def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("--extract", action="store_true", help="fija las consultas desde bench/work/")
    ap.add_argument("--extract-grep", action="store_true", help="fija los Grep nativos desde bench/work/")
    ap.add_argument("--grep", action="store_true", help="mide los Grep nativos con rg")
    ap.add_argument("--suite", help="otro corpus con sus preguntas y consultas (JSON)")
    ap.add_argument("--blind", choices=["search", "rg", "rg-words", "words"],
                    help="usa las consultas sin sesgo del suite (`blind`) en esa forma")
    ap.add_argument("--familiar", action="store_true",
                    help="traduce las consultas `search` viejas a `rg … --words` (v0.2.1)")
    ap.add_argument("--unicorn", help="binario de unicorn (por defecto el del PATH)")
    ap.add_argument("--out", help="CSV de salida")
    a = ap.parse_args()
    global BLIND, FAMILIAR
    BLIND = a.blind
    FAMILIAR = a.familiar
    if a.extract:
        extract()
        return
    if a.extract_grep:
        extract_grep()
        return
    if a.grep:
        if not a.out:
            sys.exit("falta --out")
        measure_grep(Path(a.out), a.suite)
        return
    unicorn = a.unicorn or shutil.which("unicorn")
    if not unicorn or not a.out:
        sys.exit("falta --out o unicorn en el PATH")
    if Path(unicorn).exists():
        unicorn = str(Path(unicorn).resolve())
    measure(unicorn, Path(a.out), a.suite)


if __name__ == "__main__":
    main()
