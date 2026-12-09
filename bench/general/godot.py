"""Código de Godot para el caso G1: descarga explícita, caché local y extracción verificada."""
import argparse
import os
import re
import subprocess
import tempfile
import zipfile
from pathlib import Path

ORIGIN = 'https://github.com/godotengine/godot.git'
TAG = '4.3-stable'
SHA = '77dcf97d82cbfe4e4615475fa52ca03da645dbd8'


def archive(cache):
    path = cache / f'godot-{SHA}.zip'
    if not path.is_file():
        raise ValueError('Falta el código de Godot para G1. Descargalo una vez con '
                         '`python bench/general/godot.py --download` (clon superficial, cientos de MB).')
    return path


def download(cache):
    cache.mkdir(parents=True, exist_ok=True)
    target = cache / f'godot-{SHA}.zip'
    if target.is_file():
        return target
    with tempfile.TemporaryDirectory(dir=cache) as tmp:
        clone = Path(tmp) / 'clone'
        git('clone', '--depth=1', '--branch', TAG, '--single-branch', ORIGIN, clone)
        if git('-C', clone, 'rev-parse', 'HEAD') != SHA:
            raise ValueError('El tag ya no corresponde a la revisión fijada.')
        packed = Path(tmp) / 'source.zip'
        git('-C', clone, 'archive', '--format=zip', '-o', packed, SHA)
        packed.replace(target)
    return target


def extract(source, workspace):
    workspace = workspace.resolve()
    with zipfile.ZipFile(source) as src:
        # git archive guarda el commit como comentario del ZIP.
        if src.comment != SHA.encode() or 'main/main.cpp' not in src.namelist():
            raise ValueError('El ZIP no identifica la revisión esperada.')
        for entry in src.infolist():
            if not (workspace / entry.filename).resolve().is_relative_to(workspace):
                raise ValueError('Ruta fuera del corpus')
        src.extractall(workspace)
    reference(workspace)


def reference(workspace):
    # La rúbrica depende de este bloque; si la revisión no lo tiene, no se mide.
    source = (workspace / 'main/main.cpp').read_text(encoding='utf-8')
    lines = source.splitlines()
    for i, line in enumerate(lines):
        if re.search(r'==\s*"--headless"', line):
            block = '\n'.join(lines[i:i + 8]).split('{', 1)[-1].split('}')[0]
            if assigns(block, source, 'display_driver', '"headless"') and assigns(block, source, 'audio_driver', '"Dummy"'):
                return {'source': 'main/main.cpp', 'line': i + 1, 'branch': block}
    raise ValueError('La revisión no satisface la rúbrica de --headless. Revisar antes de medir.')


def assigns(block, source, variable, literal):
    # El bloque asigna a esa variable el literal directo o una constante definida con ese literal
    # en el mismo archivo (`static const String NOMBRE("valor");`).
    if re.search(rf'\b{variable}\s*=\s*{re.escape(literal)}\s*;', block):
        return True
    for name in re.findall(rf'\b{variable}\s*=\s*([A-Z_]+)\s*;', block):
        if re.search(rf'static\s+const\s+String\s+{name}\s*\(\s*{re.escape(literal)}\s*\)', source):
            return True
    return False


def git(*args):
    return subprocess.check_output(['git', *map(str, args)], text=True).strip()


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--download', action='store_true', required=True)
    parser.add_argument('--work-root', type=Path,
                        default=Path(os.environ.get('PUBLIC', tempfile.gettempdir())) / 'unicorn-bench')
    args = parser.parse_args()
    print(download(args.work_root.resolve() / 'cache'))
