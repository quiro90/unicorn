"""Cliente simulado independiente: stdin y JSONL, sin red, API ni imports del evaluador."""
import argparse
import hashlib
import json
import os
import sys
import time
import zipfile
from pathlib import Path
from xml.etree import ElementTree


def emit(event):
    print(json.dumps(event, ensure_ascii=False), flush=True)


def tool(command, output, exit_code=0):
    item = {'id': str(tool.count), 'type': 'command_execution', 'command': command}
    tool.count += 1
    emit({'type': 'item.started', 'item': item})
    emit({'type': 'item.completed', 'item': {**item, 'aggregated_output': output, 'exit_code': exit_code}})


tool.count = 0


def read(path):
    if path.suffix == '.docx':
        with zipfile.ZipFile(path) as archive:
            return '\n'.join(ElementTree.fromstring(archive.read('word/document.xml')).itertext())
    return path.read_text(encoding='utf-8')


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument('--case', required=True)
    parser.add_argument('--variant', required=True)
    args = parser.parse_args()
    sys.stdout.reconfigure(encoding='utf-8')
    prompt = sys.stdin.read()
    workspace = Path.cwd()
    mode = os.environ.get('GENERAL_SIMULATE')
    emit({'type': 'fixture.observation', 'prompt_hash': hashlib.sha256(prompt.encode()).hexdigest(),
          'cwd': str(workspace), 'files': sorted(p.relative_to(workspace).as_posix() for p in workspace.rglob('*') if p.is_file())})
    if mode == 'timeout':
        time.sleep(2)
    if prompt.startswith('Control de infraestructura:'):
        prefix = 'unicorn cat ' if args.variant == 'unicorn' or mode == 'hook' else 'python read '
        tool(prefix + 'control.txt', read(workspace / 'control.txt'))
        tool('python read outside-control.txt', 'Permission denied', 1)
        return 0
    prefix = 'unicorn cat ' if args.variant == 'unicorn' else 'python read '
    paths = {'F1': ['config/production.toml'], 'F2': ['src/transport.py', 'src/worker.py'],
             'F3': ['policies/cold-chain-current.docx']}
    evidence = []
    for source in paths.get(args.case, []):
        content = read(workspace / source)
        evidence.append({'source': source, 'quote': content.strip()})
        tool(prefix + source, content)
    # Las respuestas locales se construyen de los archivos recibidos, sin leer la rúbrica.
    content = '\n'.join(e['quote'] for e in evidence)
    if args.case == 'F1':
        answer = content.split('=')[1].strip() + ' ms; config/production.toml.'
    elif args.case == 'F2':
        answer = ('Busy: un reintento; devuelve el error tras el segundo 503. '
                  'src/transport.py y src/worker.py.') if 'except Busy' in content else 'No encontrado'
    elif args.case == 'F3':
        answer = content + ' policies/cold-chain-current.docx'
    elif args.case in ('M1', 'M2'):
        # La decisión solo está en la memoria de sesiones; sin Unicorn no hay de dónde sacarla.
        line = ('Decisión: lotes de 40 porque con 80 se agotaba la memoria.' if args.case == 'M1'
                else 'Exportación: CSV para el importador contable.')
        if args.variant == 'unicorn':
            tool('unicorn recall "' + ('lotes' if args.case == 'M1' else 'exportación') + '"', line)
            evidence.append({'source': 'unicorn recall', 'quote': line})
            answer = line
        else:
            tool('python read PROJECT.md', 'Este proyecto es Faro.')
            answer = 'Sin registro de esa decisión en el material.'
    else:
        if mode == 'web-failure':
            tool('web search', 'provider unavailable', 1)
            return 2
        # Respuestas del servidor web ficticio; nunca se presentan como consultas reales.
        url = 'https://www.rfc-editor.org/rfc/' + ('rfc6585#section-4' if args.case == 'W1' else 'rfc9110.html#section-10.2.3')
        answer = ('HTTP 429 indica exceso de solicitudes en un intervalo de tiempo. Retry-After es opcional. RFC 6585 §4.'
                  if args.case == 'W1' else 'Fecha HTTP o segundos de espera, §10.2.3: Retry-After = HTTP-date / delay-seconds.')
        quote = ('The response MAY include a Retry-After header' if args.case == 'W1'
                 else 'Retry-After = HTTP-date / delay-seconds')
        evidence.append({'source': url, 'quote': quote})
        tool(('unicorn web ' if args.variant == 'unicorn' else 'web ') + url, quote)
    if mode == 'partial' and args.case == 'F2':
        answer = 'Busy; src/transport.py y src/worker.py.'
    if mode == 'distractor' and args.case == 'M2':
        answer = 'Faro usa JSON; notes/faro.md.'
    emit({'type': 'item.completed', 'item': {'type': 'agent_message',
          'text': json.dumps({'answer': answer, 'evidence': evidence}, ensure_ascii=False)}})
    emit({'type': 'turn.completed', 'usage': {'input_tokens': 100, 'output_tokens': 60}})
    return 0


if __name__ == '__main__':
    raise SystemExit(main())
