"""Smoke local con el binario real: no usa Gemma, red ni API."""
import argparse
import json
import shutil
import subprocess
import tempfile
from pathlib import Path

from profiles import environment, isolated_install
from scenarios import docx, materialize, seed_memory


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--unicorn', default=shutil.which('unicorn'))
    parser.add_argument('--work-root', required=True)
    args = parser.parse_args()
    root = Path(tempfile.mkdtemp(prefix='recall-check-', dir=args.work_root))
    results = {}
    for case, query, required, forbidden in (
            ('M1', 'lotes', ['40', '80'], []),
            ('M2', 'exportación', ['CSV', 'contable'], ['JSON'])):
        workspace = root / case
        workspace.mkdir()
        materialize(workspace, case, 261208)
        home = root / (case + '-unicorn')
        home.mkdir()
        binary, _ = isolated_install(args.unicorn, home)
        (home / 'unicorn.toml').write_text('[sessions]\nenabled = true\n', encoding='utf-8')
        seed_memory(home, workspace)
        env = environment(root / (case + '-home'), home, str(Path(binary).parent))
        result = subprocess.run([binary, 'recall', query], cwd=workspace, env=env, capture_output=True,
                                text=True, encoding='utf-8', errors='replace', timeout=15)
        ok = result.returncode == 0 and all(word in result.stdout for word in required) and not any(word in result.stdout for word in forbidden)
        results[case] = {'ok': ok, 'stdout': result.stdout, 'stderr': result.stderr, 'exit_code': result.returncode}
        subprocess.run([binary, 'engine', '--stop'], env=env, capture_output=True, timeout=5)
    document = root / 'policy.docx'
    document.write_bytes(docx('Política vigente. Ante el fallo del sensor, el envío refrigerado puede conservarse 45 minutos.'))
    result = subprocess.run([binary, 'cat', str(document)], cwd=root, env=env, capture_output=True,
                            text=True, encoding='utf-8', errors='replace', timeout=10)
    results['F3-reader'] = {'ok': result.returncode == 0 and '45 minutos' in result.stdout,
                            'stdout': result.stdout, 'stderr': result.stderr, 'exit_code': result.returncode}
    (root / 'result.json').write_text(json.dumps(results, ensure_ascii=False, indent=2), encoding='utf-8')
    print(root / 'result.json')
    print({case: row['ok'] for case, row in results.items()})
    return 0 if all(row['ok'] for row in results.values()) else 1


if __name__ == '__main__':
    raise SystemExit(main())
