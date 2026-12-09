"""Limpia los temporales de una corrida terminada de bench/general."""
import argparse
import json
import re
import shutil
from pathlib import Path

# <fecha UTC>_<agente>_<modelo>_<id>, como la reserva create_run_directory.
RUN_NAME = r'\d{4}-\d{2}-\d{2}_\d{2}-\d{2}-\d{2}Z_[A-Za-z0-9._-]+'


def clean(run, dry_run=False):
    run = run.resolve(strict=True)
    repo = Path(__file__).resolve().parents[2]
    if run.is_relative_to(repo) or not re.fullmatch(RUN_NAME, run.name):
        raise ValueError('Indicá la carpeta externa RUN de la corrida.')
    state = json.loads((run / 'run.json').read_text(encoding='utf-8'))
    work_root = Path(state['work_root'])
    # Un run.json alterado no puede llevar el borrado a otra raíz: la corrida cuelga de su raíz.
    if run.parent != work_root.resolve() / 'runs':
        raise ValueError(f'La corrida no está en {work_root / "runs"}')
    targets = []
    for field in ('corpus', 'profiles'):
        path = Path(state[field])
        if path != work_root / field / run.name:
            raise ValueError(f'Ruta inesperada en {field}: {path}')
        if path.exists() and not path.is_dir():
            raise ValueError(f'Se esperaba una carpeta: {path}')
        targets.append(path)

    # Validar ambas rutas antes de eliminar cualquiera. Una limpieza parcial se puede repetir.
    for path in targets:
        if path.exists():
            if dry_run:
                print(f'Se eliminaría {path}')
            else:
                shutil.rmtree(path)
                print(f'Eliminado {path}')


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--run', required=True, type=Path)
    parser.add_argument('--dry-run', action='store_true', help='Mostrar qué carpetas se eliminarían')
    args = parser.parse_args()
    try:
        clean(args.run, args.dry_run)
    except (KeyError, ValueError, TypeError, OSError) as error:
        parser.exit(1, f'No se completó la limpieza: {error}\n')
