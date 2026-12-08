#!/usr/bin/env python3
"""Registra a mano una corrida del modo manual (agentes sin CLI) en el CSV de resultados.

  python bench/archive/record.py --agent minimax --model <modelo> --question q01 --variant native \\
      --answer respuesta.md --duration 42 [--run 1] [--tokens-in N] [--tokens-out N] \\
      [--tokens-cache N] [--cost X] [--turns N] [--tool-calls N] [--unicorn-log archivo]

Copia la respuesta a bench/work/<id>/answer.md y agrega una fila con los mismos datos de
entorno que run.py, en bench/archive/results/<fecha>-<agente>-<modelo>-<máquina>.csv (o --out).
Lo que la interfaz no muestre se deja sin pasar: queda vacío, no se estima.
Las llamadas a Unicorn salen del log del wrapper (--unicorn-log), si se usó.
"""
import argparse
import importlib.util
import json
import shutil
import sys
from datetime import datetime
from pathlib import Path

BENCH = Path(__file__).resolve().parent
spec = importlib.util.spec_from_file_location("bench_run", BENCH / "run.py")
run = importlib.util.module_from_spec(spec)
sys.dont_write_bytecode = True
spec.loader.exec_module(run)


def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("--agent", required=True)
    ap.add_argument("--model", required=True)
    ap.add_argument("--question", required=True)
    ap.add_argument("--variant", required=True, choices=run.VARIANTS)
    ap.add_argument("--run", type=int, default=1)
    ap.add_argument("--answer", required=True, help="archivo con la respuesta del agente")
    ap.add_argument("--duration", type=float, help="segundos desde que se pegó el prompt hasta la respuesta")
    ap.add_argument("--agent-version", default="")
    ap.add_argument("--tokens-in", type=int)
    ap.add_argument("--tokens-out", type=int)
    ap.add_argument("--tokens-cache", type=int)
    ap.add_argument("--cost", type=float)
    ap.add_argument("--turns", type=int)
    ap.add_argument("--tool-calls", type=int)
    ap.add_argument("--unicorn-log", help="log del wrapper (UNICORN_BENCH_LOG) de esta corrida")
    ap.add_argument("--unicorn", help="ruta del binario unicorn, para anotar su versión")
    ap.add_argument("--questions", default=str(BENCH / "questions.json"))
    ap.add_argument("--machine", default="")
    ap.add_argument("--runner", default="")
    ap.add_argument("--out")
    a = ap.parse_args()

    questions = {q["id"]: q for q in run.load_json(a.questions)["questions"]}
    if a.question not in questions:
        sys.exit(f"pregunta desconocida: {a.question}")
    q = questions[a.question]
    corpus = run.load_json(BENCH / "corpus.json")
    unicorn = run.resolve_exe(a.unicorn or "unicorn")

    stamp = datetime.now().strftime("%Y%m%d-%H%M%S")
    work = BENCH.parent / "work" / f"{stamp}-{run.slug(a.agent)}-{run.slug(a.model)}-{q['id']}-{a.variant}-r{a.run}-manual"
    work.mkdir(parents=True, exist_ok=True)
    answer_file = work / "answer.md"
    shutil.copyfile(a.answer, answer_file)
    calls = chars = ""
    if a.unicorn_log:
        shutil.copyfile(a.unicorn_log, work / "unicorn.log")
        calls, chars = run.unicorn_stats(work / "unicorn.log")
    elif a.variant == "native":
        calls, chars = 0, 0
    (work / "record.json").write_text(json.dumps(vars(a), ensure_ascii=False, indent=1), encoding="utf-8")

    ident = {
        "date": run.today(), "machine": a.machine or run.machine_id(), "os": run.platform.system() + " " + run.platform.release(),
        "cpu": run.cpu_name(), "runner": a.runner, "agent": a.agent, "agent_version": a.agent_version,
        "model": a.model, "unicorn_version": run.run_quiet([unicorn, "--version"]) if unicorn else "",
        "corpus_commit": corpus["commit"][:12],
    }
    row = {
        **ident, "question": q["id"], "category": q["category"],
        "reproducible": str(q.get("reproducible", True)).lower(), "variant": a.variant, "run": a.run,
        "tokens_in": a.tokens_in, "tokens_out": a.tokens_out, "tokens_cache": a.tokens_cache,
        "cost_usd": a.cost, "duration_s": a.duration, "turns": a.turns, "tool_calls": a.tool_calls,
        "unicorn_calls": calls, "unicorn_chars": chars, "exit_code": "manual", "answer_file": run.rel(answer_file),
    }
    out = Path(a.out) if a.out else BENCH / "results" / \
        f"{ident['date']}-{run.slug(a.agent)}-{run.slug(a.model)}-{run.slug(ident['machine'])}.csv"
    run.append_row(out, row)
    print(f"fila agregada a {out.as_posix()} ({q['id']} {a.variant} r{a.run})")
    return 0


if __name__ == "__main__":
    sys.exit(main())
