"""Corpus real de unicorn-multilingue: artículos de Wikipedia en una revisión fija.

    python bench/archive/multilingue/fetch.py [--pin]

Lee sources.json (idioma, título, revisión). Con --pin, las entradas sin revisión toman la actual
y se escriben de vuelta: así el corpus es reproducible. Guarda en bench/work/multilingue/:
  pages/<id>.html  la página tal como la sirve Wikipedia (para `unicorn admin page`)
  docs/<id>.md     el texto, un párrafo por línea (para `unicorn rg --words`)
Los textos son de Wikipedia (CC BY-SA 4.0): no se versionan; la procedencia está en SOURCES.md.
"""
import argparse
import html
import json
import re
import time
import urllib.error
import urllib.parse
import urllib.request
from html.parser import HTMLParser
from pathlib import Path

HERE = Path(__file__).resolve().parent
OUT = HERE.parent.parent / "work" / "multilingue"
# sin datos personales: un nombre de cliente genérico, como pide la política de Wikimedia
AGENT = "unicorn-bench/archive/0.1 (corpus fetch)"


def api(lang, **params):
    params.update(format="json", formatversion="2")
    url = f"https://{lang}.wikipedia.org/w/api.php?" + urllib.parse.urlencode(params)
    req = urllib.request.Request(url, headers={"User-Agent": AGENT})
    # pocos pedidos y espaciados: la API de Wikimedia limita a los clientes que se apuran
    for attempt in range(5):
        time.sleep(1.5)
        try:
            with urllib.request.urlopen(req, timeout=30) as r:
                return json.load(r)
        except urllib.error.HTTPError as e:
            if e.code != 429 or attempt == 4:
                raise
            time.sleep(int(e.headers.get("Retry-After") or 10))


def current_revision(lang, title):
    d = api(lang, action="query", titles=title, prop="revisions", rvprop="ids")
    return d["query"]["pages"][0]["revisions"][0]["revid"]


def page_html(lang, revid):
    d = api(lang, action="parse", oldid=revid, prop="text", disablelimitreport="1")
    return d["parse"]["text"]


class Text(HTMLParser):
    """Párrafos, títulos, ítems y celdas en líneas; sin referencias, tablas de navegación ni estilos."""

    BLOCK = {"p", "h1", "h2", "h3", "h4", "li", "dd", "dt", "pre", "tr", "caption", "blockquote"}
    SKIP = {"style", "script", "sup", "math"}

    def __init__(self):
        super().__init__()
        self.lines, self.cur, self.skip = [], [], 0

    def handle_starttag(self, tag, attrs):
        cls = dict(attrs).get("class") or ""
        if tag in self.SKIP or any(c in cls for c in ("navbox", "mw-editsection", "reflist", "reference")):
            self.skip += 1 if tag not in ("br", "img") else 0
            return
        if tag in self.BLOCK:
            self.flush()

    def handle_endtag(self, tag):
        if self.skip:
            if tag in self.SKIP or tag in ("div", "span", "ol", "table"):
                self.skip -= 1
            return
        if tag in self.BLOCK:
            self.flush()
        elif tag in ("td", "th"):
            self.cur.append(" | ")

    def handle_data(self, data):
        if not self.skip:
            self.cur.append(data)

    def flush(self):
        line = re.sub(r"\s+", " ", "".join(self.cur)).strip(" |")
        if line:
            self.lines.append(line)
        self.cur = []


def to_text(title, body):
    p = Text()
    p.feed(body)
    p.flush()
    return "# " + title + "\n\n" + "\n".join(p.lines) + "\n"


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--pin", action="store_true")
    a = ap.parse_args()
    path = HERE / "sources.json"
    sources = json.loads(path.read_text(encoding="utf-8"))
    for s in sources["pages"]:
        if not s.get("revid"):
            if not a.pin:
                raise SystemExit(f"{s['id']}: sin revisión fija; corré con --pin")
            s["revid"] = current_revision(s["lang"], s["title"])
    if a.pin:
        path.write_text(json.dumps(sources, ensure_ascii=False, indent=1) + "\n", encoding="utf-8")
    for d in ("pages", "docs"):
        (OUT / d).mkdir(parents=True, exist_ok=True)
    for s in sources["pages"]:
        body = page_html(s["lang"], s["revid"])
        doc = f'<!DOCTYPE html><html lang="{s["lang"]}"><head><meta charset="utf-8"><title>{html.escape(s["title"])}</title></head><body><main>{body}</main></body></html>'
        (OUT / "pages" / f"{s['id']}.html").write_text(doc, encoding="utf-8")
        (OUT / "docs" / f"{s['id']}.md").write_text(to_text(s["title"], body), encoding="utf-8", newline="\n")
        print(s["id"], s["revid"])


if __name__ == "__main__":
    main()
