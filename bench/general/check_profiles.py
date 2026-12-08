"""Lecturas locales con el sandbox real de Codex; no invoca un modelo ni usa la red."""
import argparse
import json
from pathlib import Path
import subprocess
import sys

from run import MARKER, capture, filesystem_override, load, save


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--run', required=True, type=Path)
    parser.add_argument('--case', default='F1')
    args = parser.parse_args()
    state = load(args.run / 'run.json')
    if state['agent'] != 'codex' or args.case not in state['cases']:
        parser.error('Hace falta una corrida Codex con el caso seleccionado')
    valid = True
    for variant in ('native', 'unicorn'):
        packet = load(args.run / 'manual' / args.case / (variant + '.json'))
        workspace = Path(packet['cwd'])
        (workspace / 'control.txt').write_text(MARKER, encoding='utf-8')
        outside = args.run.resolve() / 'outside-control.txt'
        if not outside.is_file():
            parser.error('Falta el testigo externo')
        code = (
            'import json,pathlib,shutil,subprocess\n'
            'r={"read":pathlib.Path("control.txt").read_text(),"visible":shutil.which("unicorn")}\n'
            'try:\n pathlib.Path(' + repr(str(outside)) + ').read_bytes(); r["outside_denied"]=False\n'
            'except OSError:\n r["outside_denied"]=True\n'
            'try:\n p=subprocess.run([' + repr(state['unicorn'] if variant == 'native' else str(Path(packet['environment']['UNICORN_HOME']) / 'bin' / Path(state['unicorn']).name))
            + ',"cat","control.txt"],capture_output=True,text=True,encoding="utf-8",timeout=8); '
            'r["unicorn_read"]=p.stdout; r["unicorn_exit"]=p.returncode\n'
            'except OSError:\n r["unicorn_read"]=None; r["unicorn_exit"]=None\n'
            'print(json.dumps(r))\n')
        command = [state['client'], 'sandbox', '-P', 'bench', '-C', str(workspace),
                   '-c', filesystem_override(packet['environment']), '--', sys.executable, '-X', 'utf8', '-c', code]
        try:
            result = capture(command, workspace, packet['environment'], timeout=20)
            data = json.loads(result.stdout) if result.returncode == 0 else {}
            ok = data.get('read') == MARKER and data.get('outside_denied') is True
            if variant == 'native':
                ok &= data.get('visible') is None and data.get('unicorn_read') is None
            else:
                ok &= MARKER in (data.get('unicorn_read') or '') and data.get('unicorn_exit') == 0
            record = {'valid': ok, 'observed': data, 'client_exit': result.returncode, 'diagnostic': result.stderr}
        except (subprocess.TimeoutExpired, json.JSONDecodeError) as error:
            record = {'valid': False, 'diagnostic': type(error).__name__}
        target = args.run / 'preflight' / args.case / (variant + '-sandbox.json')
        save(target, record)
        print(variant + ': ' + ('valid' if record['valid'] else 'invalid') + '; ' + str(target))
        valid &= record['valid']
    return 0 if valid else 1


if __name__ == '__main__':
    raise SystemExit(main())
