"""Prueba offline pequeña. Uso: python bench/archive/visible.py target/debug/unicorn.exe

Imprime por caso y presupuesto: ruta/caso, presupuesto, ubicación (0/1), evidencia en el cuerpo
correcto (0/1) y tokens estimados de la salida. El caso web suma `isolated`: 1 si el código
salió sin su condición (fallo aunque no haya evidencia que contar)."""
import json
import shutil
import os
import re
import subprocess
import sys
import tempfile
from pathlib import Path


def local_body(output, path):
    current = None
    body = []
    located = False
    for line in output.splitlines():
        header = re.match(r"^\[\d+\] (.+?):\d+-\d+", line)
        match = re.match(r"^(.+?):\d+:(.*)$", line)
        if header:
            current = header[1]
            located |= current == path
        elif line.startswith("--"):
            current = None
        elif current == path and (row := re.match(r"^\d+[:-](.*)$", line)):
            body.append(row[1])
        elif match and match[1] == path:
            located = True
            body.append(match[2])
        elif re.fullmatch(re.escape(path) + r":\d+-\d+.*", line):
            located = True
    return located, "\n".join(body)


def main(binary):
    assert local_body("[1] a.rs:1-99\n…", "a.rs") == (True, "")
    with tempfile.TemporaryDirectory() as tmp:
        root = Path(tmp)
        home = root / ".home"
        home.mkdir()
        env = dict(os.environ, UNICORN_HOME=str(home), UNICORN_STATS="0")
        filler = "    // " + "detail " * 14 + "\n"
        value = "let refresh_delay = 731;"
        (root / "long.rs").write_text("fn configure() {\n" + filler * 16 +
                                     "    " + value + "\n" + filler * 16 + "}\n", encoding="utf8")
        for name, line in [("a", "fn read() { use_it(TTL_SECS); } // cache refresh"),
                           ("b", "const TTL_SECS: u64 = 120;"),
                           ("c", "fn other() { use_it(TTL_SECS); }")]:
            (root / (name + ".rs")).write_text(line, encoding="utf8")
        (root / "symbol.rs").write_text("const İD_VALUE: u64 = 7;\n", encoding="utf8")
        cases = [("long.rs", value, ["cat", "long.rs", "--words", "refresh_delay"]),
                 ("b.rs", "const TTL_SECS: u64 = 120;", ["rg", "TTL_SECS", "--words", "cache refresh"]),
                 ("symbol.rs", "İD_VALUE: u64 = 7", ["rg", "İD_VALUE"])]
        catalog = Path(__file__).resolve().parent / "multilingue"
        source = catalog.parent.parent / "work/multilingue/docs"
        if source.is_dir():
            shutil.copytree(source, root / "docs")
            for q in json.loads((catalog / "queries.json").read_text(encoding="utf8"))["local"]:
                if q["id"] in ("ja-nl2", "zh-nl1"):
                    ev = q["evidence"]
                    cases.append((ev["path"], ev["text"], ["rg", "--words", q["words"], "docs"]))
        for budget in (400, 800, 1100):
            (home / "unicorn.toml").write_text(
                f"[output]\ncontent_tokens={min(800, budget)}\ntotal_tokens={budget}\n", encoding="utf8")
            for path, expected, args in cases:
                out = subprocess.run([binary, *args], cwd=root, env=env, check=True,
                                     capture_output=True, encoding="utf8").stdout
                located, body = local_body(out, path)
                tokens = (len(out) * 5 + 11) // 12
                print(path, budget, int(located), int(expected in body), tokens)

        condition = "Only enable retries for idempotent requests."
        code = "retry_request();"
        page = root / "page.html"
        # 30 y 60: cabe el código solo, no el par (presión)
        for budget in (30, 60, 400, 600, 800, 1100):
            (home / "unicorn.toml").write_text(f"[web]\ncontent_tokens={budget}\n", encoding="utf8")
            html = "<h1>Manual</h1><p>" + "General information about settings. " * 8 + "</p><h2>Usage</h2><p>" + condition + "</p><pre>" + code + "</pre>"
            page.write_text("<main>" + html + "</main>", encoding="utf8")
            out = subprocess.run([binary, "admin", "page", str(page), "retry_request"],
                                 cwd=root, env=env, check=True, capture_output=True, encoding="utf8").stdout
            section = re.search(r"^## Usage[^\n]*\n(.*?)(?=^## |^-- |\Z)", out, re.M | re.S)
            body = section[1] if section else ""
            isolated = code in out and condition not in out
            print("web-pair", budget, int(bool(section)), int(condition in body and code in body),
                  (len(out) * 5 + 11) // 12, "isolated=%d" % isolated)


if __name__ == "__main__":
    main(str(Path(sys.argv[1]).resolve()))

