#!/usr/bin/env python3
"""Corre agentes x preguntas x variantes x corridas y guarda una fila por corrida.

Ejemplos:
  python bench/run.py --agent claude --model sonnet --question q01 --runs 1
  python bench/run.py --agent opencode --model opencode/big-pickle --bin <ruta>/opencode
  python bench/run.py --write-prompts        # solo arma bench/prompts/<variante>/<id>.md (modo manual)
  python bench/run.py --list-agents          # agentes de agents.json y si responden

Cada corrida deja bench/work/<id>/ (prompt, salida cruda, respuesta, unicorn.log) y una
fila en bench/results/<fecha>-<agente>-<modelo>-<máquina>.csv. Después: grade.py y report.py.
Requisitos: Python 3 (biblioteca estándar), git, unicorn y el CLI del agente.
"""
import argparse
import csv
import hashlib
import json
import os
import platform
import re
import shutil
import stat
import subprocess
import sys
import time
from datetime import datetime, timezone
from pathlib import Path

BENCH = Path(__file__).resolve().parent
REPO = BENCH.parent
VARIANTS = ["native", "mixed", "unicorn"]
COLUMNS = [
    "date", "machine", "os", "cpu", "runner", "agent", "agent_version", "model", "unicorn_version",
    "corpus_commit", "question", "category", "reproducible", "variant", "run",
    "ok", "grade", "tokens_in", "tokens_out", "tokens_cache", "cost_usd", "duration_s", "turns",
    "tool_calls", "unicorn_calls", "unicorn_chars", "exit_code", "answer_file", "grade_note",
]

for stream in (sys.stdout, sys.stderr):
    if hasattr(stream, "reconfigure"):
        stream.reconfigure(errors="replace")


def load_json(path):
    with open(path, encoding="utf-8") as f:
        return json.load(f)


def slug(s):
    return re.sub(r"[^A-Za-z0-9._-]+", "-", s or "default").strip("-").lower()[:40] or "default"


def machine_id():
    """Identificador estable y anónimo: sistema + hash corto del nombre del equipo."""
    h = hashlib.sha256(platform.node().encode()).hexdigest()[:6]
    return f"{platform.system().lower()}-{h}"


def rel(path):
    try:
        return Path(path).resolve().relative_to(BENCH).as_posix()
    except ValueError:
        return Path(path).name


# ---------- prompts ----------

def render_skill():
    """skills/unicorn/SKILL.md sin el encabezado, con el motor 'none' y sin fuentes MCP (como el instalador)."""
    text = (REPO / "skills" / "unicorn" / "SKILL.md").read_text(encoding="utf-8")
    text = re.sub(r"\A---\n.*?\n---\n", "", text, flags=re.S)
    out = []
    marker = re.compile(r"\s*<!-- (engine|sources): (\w+) -->\s*$")
    for line in text.splitlines():
        m = marker.search(line)
        if m:
            kind, value = m.groups()
            if (kind, value) in (("engine", "none"), ("engine", "any")):
                out.append(line[: m.start()])
            continue
        out.append(line.replace("{{web_sources}}", ""))
    return "\n".join(out).strip()


def render_agents_block():
    """El bloque que el instalador agrega a AGENTS.md (installer/agents.go, `agentsBlock`)."""
    src = (REPO / "installer" / "agents.go").read_text(encoding="utf-8")
    body = src.split("const agentsBlock = ", 1)[1].split("\n\n", 1)[0]
    parts = re.findall(r'`([^`]*)`|"((?:[^"\\]|\\.)*)"', body)
    return "".join(raw or quoted.replace('\\"', '"') for raw, quoted in parts).strip()


def build_prompt(q, variant):
    tpl = (BENCH / "prompts" / "template.md").read_text(encoding="utf-8")
    block = (BENCH / "prompts" / "variants" / f"{variant}.md").read_text(encoding="utf-8").strip()
    if "{skill}" in block:
        block = block.replace("{skill}", render_skill())
    if "{agents}" in block:
        block = block.replace("{agents}", render_agents_block())
    web_rule = "" if q.get("reproducible", True) else " o en la web (esta pregunta lo requiere)"
    return (tpl.replace("{variant_block}", block)
               .replace("{web_rule}", web_rule)
               .replace("{corpus}", "bench/" + load_json(BENCH / "corpus.json")["dir"])
               .replace("{question}", q["question"]))


def write_prompts(questions):
    n = 0
    for v in VARIANTS:
        d = BENCH / "prompts" / v
        d.mkdir(parents=True, exist_ok=True)
        for q in questions:
            (d / f"{q['id']}.md").write_text(build_prompt(q, v), encoding="utf-8", newline="\n")
            n += 1
    print(f"{n} prompts en bench/prompts/<variante>/<id>.md")


# ---------- entorno ----------

def run_quiet(cmd, **kw):
    try:
        r = subprocess.run(cmd, capture_output=True, text=True, encoding="utf-8", errors="replace", timeout=60, **kw)
        return (r.stdout or r.stderr).strip()
    except (OSError, subprocess.TimeoutExpired):
        return ""


def resolve_exe(name):
    return shutil.which(name) or (name if Path(name).exists() else None)


def cpu_name():
    if platform.system() == "Linux":
        try:
            for line in open("/proc/cpuinfo", encoding="utf-8"):
                if line.startswith("model name"):
                    return line.split(":", 1)[1].strip()
        except OSError:
            pass
    if platform.system() == "Darwin":
        out = run_quiet(["sysctl", "-n", "machdep.cpu.brand_string"])
        if out:
            return out
    return platform.processor() or platform.machine()


def check_corpus():
    c = load_json(BENCH / "corpus.json")
    path = BENCH / c["dir"]
    head = run_quiet(["git", "-C", str(path), "rev-parse", "HEAD"]) if (path / ".git").exists() else ""
    if head != c["commit"]:
        sys.exit(f"el corpus no está en el commit fijado ({c['commit'][:12]}): corré `python bench/fetch.py`")
    return c, path


def ensure_index(unicorn, corpus_path, commit, env):
    """El índice va fuera del corpus (UNICORN_INDEX_DIR) para que las búsquedas nativas no lo vean."""
    index_dir = BENCH / "work" / "index" / commit[:12]
    env["UNICORN_INDEX_DIR"] = str(index_dir)
    info_file = index_dir / "bench-index.json"
    if info_file.exists():
        return load_json(info_file)
    index_dir.mkdir(parents=True, exist_ok=True)
    print("creando el índice de Unicorn (una vez por commit) ...", flush=True)
    t0 = time.perf_counter()
    r = subprocess.run([unicorn, "index"], cwd=corpus_path, env=env, capture_output=True, text=True,
                       encoding="utf-8", errors="replace")
    secs = round(time.perf_counter() - t0, 2)
    if r.returncode != 0:
        sys.exit(f"unicorn index falló:\n{r.stderr}")
    info = {"seconds": secs, "unicorn_version": run_quiet([unicorn, "--version"]), "date": today(),
            "status": run_quiet([unicorn, "status"], cwd=corpus_path, env=env)}
    info_file.write_text(json.dumps(info, ensure_ascii=False, indent=2), encoding="utf-8")
    print(f"índice listo en {secs} s")
    return info


def today():
    return datetime.now(timezone.utc).strftime("%Y-%m-%d")


def variant_env(base_env, variant, unicorn, log_file):
    env = dict(base_env)
    bin_dir = str(BENCH / "bin")
    unicorn_dir = str(Path(unicorn).resolve().parent)
    exe_names = {"unicorn", "unicorn.exe", "unicorn.cmd"}
    parts = []
    for p in env.get("PATH", "").split(os.pathsep):
        if not p:
            continue
        try:
            has_unicorn = os.path.normcase(os.path.abspath(p)) in (os.path.normcase(unicorn_dir), os.path.normcase(bin_dir)) \
                or any((Path(p) / n).is_file() for n in exe_names)
        except OSError:
            has_unicorn = False
        if not has_unicorn:
            parts.append(p)
    if variant != "native":
        parts.insert(0, bin_dir)
        env["UNICORN_BIN"] = str(Path(unicorn).resolve())
        env["UNICORN_BENCH_LOG"] = str(log_file)
        env["UNICORN_BENCH_PYTHON"] = sys.executable
        # una sesión por corrida: la memoria de búsqueda idéntica no pasa de una corrida a otra
        env["UNICORN_SESSION"] = Path(log_file).parent.name
    else:
        for k in ("UNICORN_BIN", "UNICORN_BENCH_LOG", "UNICORN_INDEX_DIR"):
            env.pop(k, None)
    env["PATH"] = os.pathsep.join(parts)
    return env


# ---------- métricas ----------

def jsonl(text):
    for line in text.splitlines():
        line = line.strip()
        if line.startswith("{"):
            try:
                yield json.loads(line)
            except json.JSONDecodeError:
                pass


def parse_claude(out):
    m = {"answer": ""}
    tools = 0
    for ev in jsonl(out):
        if ev.get("type") == "assistant":
            for block in ev.get("message", {}).get("content", []) or []:
                if isinstance(block, dict) and block.get("type") == "tool_use":
                    tools += 1
        if ev.get("type") == "result":
            u = ev.get("usage", {}) or {}
            m.update(
                answer=ev.get("result", "") or "",
                tokens_in=u.get("input_tokens"),
                tokens_out=u.get("output_tokens"),
                tokens_cache=(u.get("cache_read_input_tokens") or 0) + (u.get("cache_creation_input_tokens") or 0),
                cost_usd=ev.get("total_cost_usd"),
                turns=ev.get("num_turns"),
            )
    m["tool_calls"] = tools
    return m


def parse_codex(out):
    m = {"answer": "", "tokens_in": 0, "tokens_out": 0, "tokens_cache": 0, "tool_calls": 0}
    for ev in jsonl(out):
        if ev.get("type") == "item.completed":
            item = ev.get("item", {})
            if item.get("type") == "agent_message":
                m["answer"] = item.get("text", "")
            elif item.get("type") not in ("reasoning", "error"):
                m["tool_calls"] += 1
        if ev.get("type") == "turn.completed":
            u = ev.get("usage", {}) or {}
            cached = u.get("cached_input_tokens") or 0
            m["tokens_in"] += (u.get("input_tokens") or 0) - cached
            m["tokens_cache"] += cached + (u.get("cache_write_input_tokens") or 0)
            m["tokens_out"] += (u.get("output_tokens") or 0) + (u.get("reasoning_output_tokens") or 0)
    return m


def parse_opencode(out):
    m = {"tokens_in": 0, "tokens_out": 0, "tokens_cache": 0, "cost_usd": 0.0, "turns": 0, "tool_calls": 0}
    texts = {}
    for ev in jsonl(out):
        part = ev.get("part", {}) or {}
        if ev.get("type") == "step_finish":
            t = part.get("tokens", {}) or {}
            cache = t.get("cache", {}) or {}
            m["tokens_in"] += t.get("input") or 0
            m["tokens_out"] += (t.get("output") or 0) + (t.get("reasoning") or 0)
            m["tokens_cache"] += (cache.get("read") or 0) + (cache.get("write") or 0)
            m["cost_usd"] += part.get("cost") or 0
            m["turns"] += 1
        elif ev.get("type") == "tool_use":
            m["tool_calls"] += 1
        elif ev.get("type") == "text":
            texts.setdefault(part.get("messageID"), []).append(part.get("text", ""))
    m["answer"] = "\n".join(list(texts.values())[-1]) if texts else ""
    return m


def parse_mcode(out):
    """Lector de `mcode exec --output-format stream-json` (MiniMax Code CLI).

    Los eventos son JSON por línea. La respuesta final está en el evento
    `exec.completed` (campo `result.output`) y las métricas de uso en
    `result.usage`. Cada llamada a herramienta es un `item.completed` de tipo
    `tool_call`. Un turno del asistente es un `agent_message` (la respuesta
    final cuenta como el último).
    """
    m = {"answer": "", "tokens_in": 0, "tokens_out": 0, "tokens_cache": 0, "tool_calls": 0, "turns": 0}
    messages = []
    for ev in jsonl(out):
        et = ev.get("type")
        if et == "exec.completed":
            r = ev.get("result", {}) or {}
            m["answer"] = r.get("output", "") or ""
            u = r.get("usage", {}) or {}
            m["tokens_in"] = u.get("inputTokens") or 0
            m["tokens_out"] = u.get("outputTokens") or 0
            m["tokens_cache"] = u.get("cacheReadTokens") or 0
        elif et == "item.completed":
            item = ev.get("item", {}) or {}
            it = item.get("type")
            if it == "tool_call":
                m["tool_calls"] += 1
            elif it == "agent_message":
                messages.append(item.get("content", "") or "")
    if not m["answer"] and messages:
        m["answer"] = messages[-1]
    m["turns"] = len(messages)
    return m


PARSERS = {
    "claude-json": parse_claude,
    "codex-json": parse_codex,
    "opencode-json": parse_opencode,
    "mcode-json": parse_mcode,
    "none": lambda out: {"answer": out},
}


def unicorn_stats(log_file):
    calls = chars = 0
    if log_file.exists():
        for line in log_file.read_text(encoding="utf-8").splitlines():
            try:
                e = json.loads(line)
            except json.JSONDecodeError:
                continue
            calls += 1
            chars += e.get("out_chars", 0)
    return calls, chars


# ---------- corrida ----------

def fill(args, values):
    return [str(a).format(**values) if "{" in str(a) else str(a) for a in args]


def build_cmd(cfg, exe, variant, values, model):
    cmd = [exe, *fill(cfg.get("run", []), values)]
    if model and cfg.get("model_args"):
        cmd += fill(cfg["model_args"], values)
    cmd += fill(cfg.get("variant_args", {}).get(variant, []), values)
    # En Windows los shims de npm (codex, mcode) son .cmd/.bat. Envolverlos con
    # "cmd /c" rompe las rutas con espacios: cmd.exe parte la línea en el primer
    # espacio y responde '"C:\Users\Juan" no se reconoce como un comando'.
    # CreateProcess ejecuta los .cmd directamente, así que se invocan sin envoltorio.
    return cmd


def run_one(job, ctx):
    q, variant, run_no = job["q"], job["variant"], job["run"]
    cfg, exe = ctx["cfg"], ctx["exe"]
    stamp = datetime.now().strftime("%Y%m%d-%H%M%S")
    work = BENCH / "work" / f"{stamp}-{ctx['agent']}-{slug(ctx['model'])}-{q['id']}-{variant}-r{run_no}"
    work.mkdir(parents=True, exist_ok=True)
    prompt = build_prompt(q, variant)
    prompt_file = work / "prompt.md"
    prompt_file.write_text(prompt, encoding="utf-8", newline="\n")
    log_file = work / "unicorn.log"
    env = variant_env(ctx["env"], variant, ctx["unicorn"], log_file)
    values = {"prompt": prompt, "prompt_file": str(prompt_file), "cwd": str(ctx["corpus_path"]),
              "model": ctx["model"] or "", "bench": str(BENCH)}
    cmd = build_cmd(cfg, exe, variant, values, ctx["model"])
    (work / "command.json").write_text(json.dumps(
        [a if a != prompt else "{prompt}" for a in cmd], ensure_ascii=False, indent=1), encoding="utf-8")

    t0 = time.perf_counter()
    try:
        r = subprocess.run(cmd, cwd=ctx["corpus_path"], env=env,
                           input=prompt if cfg.get("prompt") == "stdin" else None,
                           stdin=None if cfg.get("prompt") == "stdin" else subprocess.DEVNULL,
                           capture_output=True, text=True, encoding="utf-8", errors="replace",
                           timeout=ctx["timeout"])
        out, err, code = r.stdout, r.stderr, r.returncode
    except subprocess.TimeoutExpired as e:
        out = e.stdout.decode("utf-8", "replace") if isinstance(e.stdout, bytes) else (e.stdout or "")
        err, code = f"timeout tras {ctx['timeout']} s", "timeout"
    duration = round(time.perf_counter() - t0, 2)
    (work / "output.raw").write_text(out, encoding="utf-8")
    (work / "stderr.txt").write_text(err or "", encoding="utf-8")

    m = PARSERS[cfg.get("metrics", "none")](out)
    answer_file = work / "answer.md"
    answer_file.write_text(m.get("answer", "") or "", encoding="utf-8")
    calls, chars = unicorn_stats(log_file)
    row = {
        **ctx["ident"],
        "question": q["id"], "category": q["category"], "reproducible": str(q.get("reproducible", True)).lower(),
        "variant": variant, "run": run_no, "ok": "", "grade": "",
        "tokens_in": m.get("tokens_in", ""), "tokens_out": m.get("tokens_out", ""),
        "tokens_cache": m.get("tokens_cache", ""),
        "cost_usd": round(m["cost_usd"], 6) if isinstance(m.get("cost_usd"), (int, float)) else "",
        "duration_s": duration, "turns": m.get("turns", ""), "tool_calls": m.get("tool_calls", ""),
        "unicorn_calls": calls if variant != "native" else 0, "unicorn_chars": chars if variant != "native" else 0,
        "exit_code": code, "answer_file": rel(answer_file),
    }
    return row


def failed(row, cfg):
    """Motivo por el que una corrida no sirve como medición, o "" si sirve.

    Un timeout sí es una medición (el agente fue lento) y no se reintenta.
    """
    if row["exit_code"] == "timeout":
        return ""
    if not (BENCH / row["answer_file"]).read_text(encoding="utf-8").strip():
        return f"respuesta vacía (exit={row['exit_code']})"
    if row["exit_code"] != 0:
        return f"exit={row['exit_code']}"
    if cfg.get("metrics", "none") != "none" and row["tokens_out"] in ("", None, 0):
        return "el CLI no informó tokens"
    return ""


def append_row(csv_path, row):
    new = not csv_path.exists()
    csv_path.parent.mkdir(parents=True, exist_ok=True)
    with open(csv_path, "a", encoding="utf-8", newline="") as f:
        w = csv.DictWriter(f, fieldnames=COLUMNS)
        if new:
            w.writeheader()
        w.writerow({k: ("" if row.get(k) is None else row.get(k, "")) for k in COLUMNS})


def make_executable():
    sh = BENCH / "bin" / "unicorn"
    if os.name != "nt" and sh.exists():
        sh.chmod(sh.stat().st_mode | stat.S_IXUSR | stat.S_IXGRP | stat.S_IXOTH)


def list_agents(agents):
    for name, cfg in agents.items():
        if cfg.get("manual"):
            print(f"{name:10} manual   {cfg.get('label', '')}")
            continue
        exe = resolve_exe(os.environ.get(cfg.get("bin_env", ""), "") or cfg["bin"])
        ver = run_quiet([exe, *cfg.get("check", [])]).splitlines()[0] if exe else ""
        print(f"{name:10} {'ok' if exe and ver else 'falta':8} {cfg.get('label', '')} {ver}")


def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("--agent", help="nombre en agents.json")
    ap.add_argument("--model", default="", help="modelo del agente (se pasa con model_args)")
    ap.add_argument("--variant", default=",".join(VARIANTS), help="native,mixed,unicorn (por defecto, las tres)")
    ap.add_argument("--question", default="", help="ids separados por coma (por defecto, todas)")
    ap.add_argument("--no-web", action="store_true", help="omitir las preguntas no reproducibles (web)")
    ap.add_argument("--runs", type=int, default=3, help="corridas por pregunta y variante (por defecto 3)")
    ap.add_argument("--timeout", type=int, default=600, help="segundos por corrida (por defecto 600)")
    ap.add_argument("--unicorn", help="ruta del binario unicorn (por defecto, el del PATH)")
    ap.add_argument("--bin", help="ejecutable del agente, si no es el de agents.json")
    ap.add_argument("--questions", default=str(BENCH / "questions.json"), help="archivo de preguntas")
    ap.add_argument("--agents", default=str(BENCH / "agents.json"), help="archivo de agentes")
    ap.add_argument("--machine", default="", help="nombre de la máquina en los resultados (por defecto, anónimo)")
    ap.add_argument("--runner", default="", help="quién corre (opcional)")
    ap.add_argument("--out", help="CSV de salida (por defecto bench/results/<fecha>-<agente>-<modelo>-<máquina>.csv)")
    ap.add_argument("--write-prompts", action="store_true", help="solo escribir los prompts del modo manual")
    ap.add_argument("--list-agents", action="store_true", help="mostrar los agentes y si responden")
    ap.add_argument("--dry-run", action="store_true", help="mostrar el plan y el primer comando sin correr")
    ap.add_argument("--no-grade", action="store_true", help="no calificar ni armar el informe al terminar")
    ap.add_argument("--attempts", type=int, default=3,
                    help="intentos por corrida si vuelve sin respuesta o sin métricas (por defecto 3)")
    ap.add_argument("--max-errors", type=int, default=3,
                    help="cortar tras N preguntas seguidas sin medición (sesión, cuota o CLI roto; por defecto 3)")
    a = ap.parse_args()

    qfile = load_json(a.questions)
    questions = qfile["questions"]
    agents = load_json(a.agents)["agents"]
    if a.write_prompts:
        write_prompts(questions)
        return 0
    if a.list_agents:
        list_agents(agents)
        return 0
    if not a.agent or a.agent not in agents:
        sys.exit(f"--agent es obligatorio: {', '.join(agents)}")
    cfg = agents[a.agent]
    if cfg.get("manual"):
        sys.exit(f"{a.agent} es manual: {cfg.get('notes', '')}")

    variants = [v.strip() for v in a.variant.split(",") if v.strip()]
    bad = [v for v in variants if v not in VARIANTS]
    if bad:
        sys.exit(f"variante desconocida: {bad}")
    if a.question:
        ids = [s.strip() for s in a.question.split(",")]
        missing = [i for i in ids if i not in {q["id"] for q in questions}]
        if missing:
            sys.exit(f"preguntas desconocidas: {missing}")
        questions = [q for q in questions if q["id"] in ids]
    if a.no_web:
        questions = [q for q in questions if q.get("reproducible", True)]

    exe = resolve_exe(a.bin or os.environ.get(cfg.get("bin_env", ""), "") or cfg["bin"])
    if not exe:
        sys.exit(f"no se encontró el CLI de {a.agent} ({cfg['bin']}): pasalo con --bin")
    unicorn = resolve_exe(a.unicorn or "unicorn")
    if not unicorn:
        sys.exit("no se encontró unicorn: instalalo o pasalo con --unicorn <ruta>")
    unicorn = str(Path(unicorn).resolve())
    corpus, corpus_path = check_corpus()
    make_executable()

    base_env = dict(os.environ)
    index_info = ensure_index(unicorn, corpus_path, corpus["commit"], base_env)
    agent_version = run_quiet([exe, *cfg.get("check", [])]).splitlines()
    ident = {
        "date": today(), "machine": a.machine or machine_id(), "os": f"{platform.system()} {platform.release()}",
        "cpu": cpu_name(), "runner": a.runner, "agent": a.agent,
        "agent_version": agent_version[0] if agent_version else "", "model": a.model or "default",
        "unicorn_version": run_quiet([unicorn, "--version"]), "corpus_commit": corpus["commit"][:12],
    }
    out = Path(a.out) if a.out else BENCH / "results" / \
        f"{ident['date']}-{slug(a.agent)}-{slug(a.model)}-{slug(ident['machine'])}.csv"

    # orden: por corrida y pregunta, rotando el orden de las variantes para no favorecer a ninguna
    jobs = []
    for run_no in range(1, a.runs + 1):
        for qi, q in enumerate(questions):
            k = (qi + run_no - 1) % len(variants)
            for v in variants[k:] + variants[:k]:
                jobs.append({"q": q, "variant": v, "run": run_no})

    # reanudar: si el CSV ya existe, se saltean las combinaciones que ya tienen fila
    done = set()
    if out.exists():
        with open(out, encoding="utf-8", newline="") as f:
            done = {(r["question"], r["variant"], str(r["run"])) for r in csv.DictReader(f)}
    skipped = len(jobs)
    jobs = [j for j in jobs if (j["q"]["id"], j["variant"], str(j["run"])) not in done]
    skipped -= len(jobs)

    ctx = {"cfg": cfg, "exe": exe, "agent": a.agent, "model": a.model, "env": base_env, "unicorn": unicorn,
           "corpus_path": corpus_path, "timeout": a.timeout, "ident": ident}
    print(f"{len(jobs)} corridas: {a.agent} {ident['agent_version']} modelo={ident['model']} "
          f"unicorn={ident['unicorn_version']} índice={index_info.get('seconds')} s -> {rel(out)}")
    if skipped:
        print(f"reanuda: {skipped} ya estaban en el CSV y se saltean")
    if a.dry_run:
        j = jobs[0]
        print("primer comando:", build_cmd(cfg, exe, j["variant"], {"prompt": "{prompt}", "prompt_file": "{prompt_file}",
                                                                   "cwd": str(corpus_path), "model": a.model,
                                                                   "bench": str(BENCH)}, a.model))
        return 0
    shown = "bench/" + rel(out) if out.resolve().is_relative_to(BENCH) else str(out)
    errors = missing = 0
    for i, job in enumerate(jobs, 1):
        for attempt in range(1, a.attempts + 1):
            tag = f" (intento {attempt}/{a.attempts})" if attempt > 1 else ""
            print(f"[{i}/{len(jobs)}] {job['q']['id']} {job['variant']} r{job['run']}{tag} ...", end=" ", flush=True)
            row = run_one(job, ctx)
            print(f"{row['duration_s']} s, exit={row['exit_code']}, tokens_out={row['tokens_out']}, "
                  f"unicorn={row['unicorn_calls']}")
            problem = failed(row, cfg)
            if not problem:
                break
            print(f"    sin medición: {problem}", flush=True)
        if not problem:
            append_row(out, row)
            errors = 0
            continue
        # tras todos los intentos no se anota: al relanzar el mismo comando se vuelve a correr
        missing += 1
        errors += 1
        if a.max_errors and errors >= a.max_errors:
            print(f"\nCORTE: {errors} preguntas seguidas sin medición tras {a.attempts} intentos cada una. "
                  f"Suele ser sesión vencida, cuota agotada o un CLI que pide confirmación. Mirá "
                  f"bench/{Path(row['answer_file']).parent.as_posix()}/stderr.txt y output.raw. "
                  f"Al volver a lanzar el mismo comando, sigue desde donde quedó.", file=sys.stderr)
            return 2
    if missing:
        print(f"{missing} corridas quedaron sin medir: relanzá el mismo comando para completarlas.")
    print(f"listo: {shown}")
    if a.no_grade or a.dry_run:
        return 0
    # calificar y armar el informe sin intervención; las dudosas quedan en review para después
    sys.stdout.flush()
    py = [sys.executable, "-B"]
    env8 = dict(os.environ, PYTHONIOENCODING="utf-8")
    subprocess.run([*py, str(BENCH / "grade.py"), str(out)], env=env8)
    report = out.with_suffix(".md")
    with open(report, "w", encoding="utf-8") as f:
        subprocess.run([*py, str(BENCH / "report.py"), str(out), "--per-question"], stdout=f, env=env8)
    print(f"informe: {shown[:-4]}.md")
    return 0


if __name__ == "__main__":
    sys.exit(main())
