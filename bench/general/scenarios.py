"""Corpus reproducible; no importa código ni datos del histórico."""
import hashlib
import contextlib
import io
import json
import sqlite3
import zipfile
from pathlib import Path
from xml.etree import ElementTree

import godot

HERE = Path(__file__).resolve().parent
REPO = HERE.parent.parent
CASES = json.loads((HERE / "cases.json").read_text(encoding="utf-8"))
COMMON = ('Respondé la consigna citando rutas y pasajes de evidencia. Usá solo el material '
          'de este caso, la memoria de proyecto disponible y fuentes web públicas. No leas fuera del directorio del caso. '
          'Para DOCX podés usar: python read_docx.py DOCUMENT.docx.\n\n')
FARO = ('# Faro\nDecisión: lotes de 40 porque con 80 se agotaba la memoria.\n'
        'Exportación: CSV para el importador contable.\n'
        'Otras decisiones: interfaz azul; reuniones los martes.\n')
DELTA = '# Delta\nExportación: JSON para el panel de métricas.\n'


def digest(data):
    return hashlib.sha256(data).hexdigest()


def inventory(root):
    return {p.relative_to(root).as_posix(): digest(p.read_bytes())
            for p in sorted(root.rglob('*')) if p.is_file()}


def changed_files(root, expected):
    """Archivos del material medido que ya no coinciden con el que se preparó.

    Solo mira los archivos esperados: lo que el cliente agrega aparte no cambia la evidencia.
    """
    altered = []
    for name, value in expected.items():
        path = root / name
        if not path.is_file() or digest(path.read_bytes()) != value:
            altered.append(name)
    return sorted(altered)


def case_siblings(workspace):
    """Carpetas del material que no son de este caso: los otros casos y la otra variante.

    El agente solo puede leer el material del caso que mide; el resto se le deniega.
    """
    case = Path(workspace).resolve().parent
    siblings = [path for path in sorted(case.parent.iterdir()) if path != case]
    siblings += [path for path in sorted(case.iterdir()) if path != Path(workspace).resolve()]
    return siblings


def docx(text):
    output = io.BytesIO()
    parts = {
        '[Content_Types].xml': '<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/><Override PartName="/word/document.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.document.main+xml"/></Types>',
        '_rels/.rels': '<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument" Target="word/document.xml"/></Relationships>',
        'word/document.xml': '<w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main"><w:body><w:p><w:r><w:t>' + text + '</w:t></w:r></w:p></w:body></w:document>',
    }
    with zipfile.ZipFile(output, 'w') as archive:
        for name, data in parts.items():
            archive.writestr(zipfile.ZipInfo(name, (2026, 1, 1, 0, 0, 0)), data)
    return output.getvalue()


def read_docx(path):
    with zipfile.ZipFile(path) as archive:
        node = ElementTree.fromstring(archive.read('word/document.xml'))
    return '\n'.join(node.itertext())


def materialize(root, case, seed, cache=None):
    files = {}
    if case == 'F1':
        files = {'launch.sh': 'service --config config/production.toml\n',
                 'config/production.toml': 'retry_delay_ms = 750\n',
                 'config/development.toml': 'retry_delay_ms = 100\n',
                 'config/example.toml': 'retry_delay_ms = 200\n'}
    elif case == 'F2':
        files = {'src/transport.py': 'class Busy(Exception): pass\ndef send(status):\n    if status == 503: raise Busy("503")\n    return status\n',
                 'src/worker.py': 'from transport import Busy\ndef work(send):\n    try:\n        return send()\n    except Busy:\n        return send()  # El segundo error se propaga.\n'}
    elif case == 'F3':
        for i in range(999):
            files[f'policies/shipment-{i:04}.md'] = (
                f'# Envío refrigerado {i}; seed {seed}\nPolítica CADUCADA: '
                f'fallo del sensor, conservar {(15, 30, 60)[i % 3]} minutos.\n')
        files['policies/cold-chain-current.docx'] = docx(
            'Política vigente. Ante el fallo del sensor, el envío refrigerado puede conservarse 45 minutos.')
    elif case in ('M1', 'M2'):
        # Las decisiones solo existen en la memoria de sesiones: es lo que el agente no ve sin Unicorn.
        files = {'PROJECT.md': 'Este proyecto es Faro.\n'}
    elif case == 'G1':
        godot.extract(godot.archive(cache), root)
    for name, data in files.items():
        path = root / name
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_bytes(data if isinstance(data, bytes) else data.encode())
    # El lector es idéntico en ambos perfiles y no incluye respuestas del evaluador.
    if case == 'F3':
        (root / 'read_docx.py').write_text(
            'import sys,zipfile\nfrom xml.etree import ElementTree as E\nsys.stdout.reconfigure(encoding="utf-8")\n'
            'with zipfile.ZipFile(sys.argv[1]) as z:\n'
            ' print("\\n".join(E.fromstring(z.read("word/document.xml")).itertext()))\n', encoding='utf-8')
    return inventory(root)


def seed_memory(home, root):
    # Copia literal del esquema vigente; el smoke con el binario detecta desvíos.
    schema = (REPO / 'crates/unicorn-core/src/memory/sessions/store.rs').read_text(encoding='utf-8').split('const SCHEMA: &str = "', 1)[1].split('";', 1)[0]
    folder = home / 'memory'
    folder.mkdir(parents=True, exist_ok=True)
    with contextlib.closing(sqlite3.connect(folder / 'sessions.db')) as db:
        db.executescript(schema)
        db.execute('PRAGMA user_version=1')
        for index, (project, text) in enumerate(((root, FARO), (root / 'Delta', DELTA)), 1):
            db.execute('INSERT INTO projects(id,root) VALUES(?,?)', (index, str(project.resolve())))
            db.execute('INSERT INTO topics(id,project,title,tags,updated) VALUES(?,?,?,?,?)', (index, index, 'Faro' if index == 1 else 'Delta', 'lotes exportación memoria', '2026-12-08'))
            db.execute('INSERT INTO notes(id,topic,title,tags,unverified,agent,session,at,offset) VALUES(?,?,?,?,?,?,?,?,?)', (index, index, 'Decisiones', '', '', 'fixture', 'fixture', '2026-12-08', 0))
            for line in text.splitlines()[1:]:
                db.execute('INSERT INTO lines(note,topic,text) VALUES(?,?,?)', (index, index, line))
        db.commit()
