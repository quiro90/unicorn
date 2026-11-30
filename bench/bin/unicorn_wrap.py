"""Wrapper de Unicorn para el benchmark.

Ejecuta el unicorn real y agrega una línea JSON por llamada a UNICORN_BENCH_LOG:
argumentos, segundos, código de salida y largo de la salida. Así se cuentan las
llamadas con cualquier agente. Lo lanzan `unicorn` (sh) y `unicorn.cmd`.

Variables:
  UNICORN_BIN        ruta del unicorn real (la fija run.py)
  UNICORN_BENCH_LOG  archivo de log (bench/work/<corrida>/unicorn.log)
"""
import json
import os
import shutil
import subprocess
import sys
import time


def real_unicorn():
    exe = os.environ.get("UNICORN_BIN")
    if exe:
        return exe
    here = os.path.dirname(os.path.abspath(__file__))
    path = os.pathsep.join(p for p in os.environ.get("PATH", "").split(os.pathsep)
                           if p and os.path.abspath(p) != here)
    return shutil.which("unicorn", path=path)


def main():
    exe = real_unicorn()
    if not exe:
        sys.stderr.write("unicorn: no se encontró el binario real (UNICORN_BIN o PATH)\n")
        return 127
    t0 = time.perf_counter()
    r = subprocess.run([exe, *sys.argv[1:]], stdin=sys.stdin, capture_output=True)
    secs = time.perf_counter() - t0
    sys.stdout.buffer.write(r.stdout)
    sys.stdout.buffer.flush()
    sys.stderr.buffer.write(r.stderr)
    sys.stderr.buffer.flush()
    log = os.environ.get("UNICORN_BENCH_LOG")
    if log:
        entry = {
            "t": round(time.time(), 3),
            "args": sys.argv[1:],
            "secs": round(secs, 3),
            "rc": r.returncode,
            "out_chars": len(r.stdout.decode("utf-8", "replace")),
        }
        with open(log, "a", encoding="utf-8") as f:
            f.write(json.dumps(entry, ensure_ascii=False) + "\n")
    return r.returncode


if __name__ == "__main__":
    sys.exit(main())
