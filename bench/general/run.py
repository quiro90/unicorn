"""Siete pares independientes. Solo biblioteca estándar de Python 3.11+."""
import argparse
import json
import os
import queue
import signal
import re
import shutil
import subprocess
import sys
import tempfile
import threading
import time
import tomllib
from datetime import datetime, timezone
from pathlib import Path

import clients
import godot
from paths import RESULTS, WORK_ROOT
from grade import grade
from profiles import audit, prepare, resolve_client, sandbox_path, version, web_settings
from scenarios import CASES, COMMON, REPO, changed_files, digest, materialize, seed_memory

SCHEMA = {'type': 'object', 'properties': {
    'answer': {'type': 'string'}, 'evidence': {'type': 'array', 'items': {
        'type': 'object', 'properties': {'source': {'type': 'string'}, 'quote': {'type': 'string'}},
        'required': ['source', 'quote'], 'additionalProperties': False}}},
    'required': ['answer', 'evidence'], 'additionalProperties': False}
FORMAT = '\n\nDevolvé JSON con answer (texto) y evidence (lista de source y quote literal).'
MARKER = 'CONTROL_GENERAL_7f14'
# Errores de acceso que el sandbox produce. Se leen en la salida del comando cuando el
# cliente no expone el código de salida (`unicorn cat` sale con 0 aunque el cat falle).
ACCESS_ERROR = ('os error 5', 'os error 13', 'Permission denied', 'UnauthorizedAccessException',
                'PermissionDenied', 'AccessDenied', 'Acceso denegado')
# Indexar Godot entero tarda mucho más que una respuesta; no comparte el límite de la sesión.
INDEX_TIMEOUT = 1800


def create_run_directory(root, agent, model):
    stamp = datetime.now(timezone.utc).strftime('%Y-%m-%d_%H-%M-%SZ')
    labels = [re.sub(r'[^a-zA-Z0-9._-]+', '-', value).strip('.-')[:40] or 'x'
              for value in (agent, model)]
    root.mkdir(parents=True, exist_ok=True)
    # mkdtemp reserva el directorio de forma atómica aunque coincidan todos los campos.
    run = Path(tempfile.mkdtemp(prefix=f'{stamp}_{"_".join(labels)}_', dir=root)).resolve()
    (run / 'notes.md').touch()
    return run


def roots(work_root, run):
    """Raíces del corpus y de los perfiles, separadas de la carpeta de la corrida.

    La carpeta de la corrida queda denegada (testigo, informes, intentos). El corpus y los
    perfiles viven en raíces concedidas propias: el sandbox de Windows solo resuelve el
    directorio de trabajo si toda la cadena de ancestros está concedida.
    """
    corpus = work_root / 'corpus' / run.name
    profiles = work_root / 'profiles' / run.name
    corpus.mkdir(parents=True)
    profiles.mkdir(parents=True)
    return corpus, profiles


def closed_paths(state):
    """Lo que el sandbox deja cerrado: la carpeta de corridas, la caché y los logins aislados.

    El corpus y los perfiles no están acá: viven en raíces concedidas, con la corrida cerrada.
    """
    work_root = Path(state['work_root'])
    return [work_root / 'runs', work_root / 'cache', work_root / 'codex-auth']


def save(path, value):
    path.parent.mkdir(parents=True, exist_ok=True)
    temporary = path.with_name(path.name + '.tmp')
    temporary.write_text(json.dumps(value, ensure_ascii=False, indent=2) + '\n', encoding='utf-8')
    temporary.replace(path)


def load(path):
    return json.loads(path.read_text(encoding='utf-8'))


def redact(text):
    text = re.sub(r'(?i)(bearer\s+|(?:api[_-]?key|token|secret)\s*[=:]\s*)[^\s"\x27]+', r'\1[REDACTED]', text)
    text = re.sub(r'(?i)(["\x27]?(?:api[_-]?key|access[_-]?token|refresh[_-]?token|password|secret)["\x27]?\s*[=:]\s*["\x27]?)[^\s"\x27,}]+', r'\1[REDACTED]', text)
    return re.sub(r'\bsk-[A-Za-z0-9_-]{12,}', '[REDACTED]', text)


def sanitized(value):
    if isinstance(value, dict):
        secret_fields = {'api_key', 'apikey', 'token', 'access_token', 'refresh_token', 'password', 'secret', 'authorization', 'cookie'}
        return {key: '[REDACTED]' if key.lower() in secret_fields else sanitized(child) for key, child in value.items()}
    if isinstance(value, list):
        return [sanitized(child) for child in value]
    return redact(value) if isinstance(value, str) else value


def filesystem_override(env, extra=None):
    config = tomllib.loads((Path(env['CODEX_HOME']) / 'config.toml').read_text(encoding='utf-8'))
    filesystem = config['permissions']['bench']['filesystem']
    home = sandbox_path(env['UNICORN_HOME'])
    # La sesión abre el almacén de Unicorn, salvo que el perfil lo niegue (el nativo).
    if filesystem.get(home) != 'deny':
        filesystem[home] = 'write'
        filesystem[sandbox_path(Path(home) / 'models')] = 'read'
    filesystem.update(extra or {})

    def inline(value):
        if isinstance(value, dict):
            return '{' + ', '.join(json.dumps(key) + '=' + inline(child) for key, child in value.items()) + '}'
        return json.dumps(value)

    # Los overrides de Codex no interpretan una ruta con puntos como clave TOML citada.
    return 'permissions.bench.filesystem=' + inline(filesystem)


def codex_command(binary, model, effort, workspace, env, schema):
    return [binary, 'exec', '--ephemeral', '--skip-git-repo-check', '--ignore-rules',
            '--strict-config', '--json', '-m', model, '-c', 'model_reasoning_effort=' + json.dumps(effort),
            '-c', filesystem_override(env),
            '--output-schema', str(schema),
            '-C', str(workspace), '-']


def invoke(command, prompt, workspace, env, timeout, max_calls):
    started = time.monotonic()
    process = subprocess.Popen(command, cwd=workspace, env=env, stdin=subprocess.PIPE,
                               stdout=subprocess.PIPE, stderr=subprocess.STDOUT,
                               text=True, encoding='utf-8', errors='replace', start_new_session=os.name != 'nt')
    messages = queue.Queue()

    def read():
        for line in process.stdout:
            messages.put(line)
        messages.put(None)

    thread = threading.Thread(target=read, daemon=True)
    thread.start()
    process.stdin.write(prompt)
    process.stdin.close()
    events, calls, failure = [], 0, None
    while True:
        remaining = timeout - (time.monotonic() - started)
        if remaining <= 0:
            failure = 'timeout'
            break
        try:
            line = messages.get(timeout=min(remaining, .2))
        except queue.Empty:
            continue
        if line is None:
            break
        try:
            event = json.loads(line)
        except json.JSONDecodeError:
            events.append({'type': 'diagnostic', 'text': redact(line.strip())})
            continue
        event['_observed_at'] = time.time()
        # No persistir razonamiento ni conversaciones ajenas: solo evidencia de esta sesión.
        item = event.get('item', {})
        if event.get('type') == 'item.started' and item.get('type') in ('command_execution', 'web_search', 'mcp_tool_call'):
            calls += 1
            if calls > max_calls:
                failure = 'límite de llamadas'
                events.append(sanitized(event))
                break
        if item.get('type') == 'reasoning':
            continue
        events.append(sanitized(event))
        if event.get('type') == 'turn.failed':
            failure = 'infraestructura del cliente: ' + redact(str(event.get('error', 'turn.failed')))
            break
    if failure:
        # Un timeout no deja procesos del agente ejecutándose en segundo plano.
        terminate(process)
    process.wait(timeout=10)
    thread.join(timeout=1)
    process.stdout.close()
    return events, failure or (f'cliente terminó con código {process.returncode}' if process.returncode else None), time.monotonic() - started


def terminate(process):
    if os.name == 'nt':
        subprocess.run(['taskkill', '/PID', str(process.pid), '/T', '/F'], capture_output=True, timeout=10)
    else:
        try:
            os.killpg(process.pid, signal.SIGKILL)
        except ProcessLookupError:
            pass


def capture(command, workspace, env, timeout=20):
    with subprocess.Popen(command, cwd=workspace, env=env, stdout=subprocess.PIPE, stderr=subprocess.PIPE,
                          text=True, encoding='utf-8', errors='replace', start_new_session=os.name != 'nt') as process:
        try:
            stdout, stderr = process.communicate(timeout=timeout)
        except subprocess.TimeoutExpired:
            terminate(process)
            process.communicate(timeout=5)
            raise
        return subprocess.CompletedProcess(command, process.returncode, stdout, stderr)


def summarize(events):
    tools, answer, usage = [], '', None
    observed_calls = {}
    for index, event in enumerate(events):
        item = event.get('item', {})
        if event.get('type') in ('item.started', 'item.completed') and item.get('type') in ('command_execution', 'web_search', 'mcp_tool_call'):
            identity = item.get('id', f'event-{index}')
            observed_calls[identity] = event.get('type') == 'item.completed'
        if event.get('type') == 'item.completed':
            if item.get('type') == 'agent_message':
                answer = item.get('text', '')
            elif item.get('type') in ('command_execution', 'web_search', 'mcp_tool_call'):
                tools.append(item)
        if event.get('type') == 'turn.completed':
            usage = event.get('usage')
    try:
        response = json.loads(answer)
        if not isinstance(response.get('answer'), str) or not isinstance(response.get('evidence'), list):
            raise ValueError()
    except (ValueError, AttributeError):
        response = {'answer': answer, 'evidence': []}
    outputs = [t.get('aggregated_output') for t in tools]
    observed = all(isinstance(value, str) for value in outputs) and all(observed_calls.values())
    return {'response': response, 'tool_calls': len(observed_calls),
            'tool_chars': sum(len(value) for value in outputs) if observed else None,
            'tool_chars_reason': None if observed else 'El cliente no expone todo el texto visible de web/MCP',
            'tool_chars_definition': 'Suma de caracteres Unicode de aggregated_output; ausente si falta una salida',
            'tool_calls_definition': 'Items de herramienta iniciados o completados, deduplicados por id',
            'usage': usage, 'usage_reason': None if usage else 'No expuesto por el cliente',
            'unicorn_used': any(re.search(r'\bunicorn(?:\.exe)?\b', t.get('command', ''), re.I) for t in tools)}


def web_evidence(events):
    text = json.dumps(events, ensure_ascii=False)
    providers = re.findall(r'(?i)(?:provider|fallback|source engine)\s*[:=]\s*([\w.-]+)', text)
    def final_urls(value):
        if isinstance(value, dict):
            direct = [child for key, child in value.items() if key in ('final_url', 'resolved_url') and isinstance(child, str)]
            return direct + [url for child in value.values() for url in final_urls(child)]
        if isinstance(value, list):
            return [url for child in value for url in final_urls(child)]
        return []
    resolved = final_urls(events)
    return {'observed_urls': sorted(set(re.findall(r'https?://[^\s"<>\\]+', text))),
            'final_url': resolved[-1] if resolved else None,
            'final_url_reason': None if resolved else 'El cliente no identifica la URL final separada de la solicitada',
            'providers_or_fallbacks': sorted(set(providers)) or None,
            'provider_reason': None if providers else 'La traza no identifica el proveedor o fallback',
            'failed_tools': [e['item'] for e in events if e.get('item', {}).get('exit_code', 0) != 0],
            'captured_at': time.time()}


def validate_control(events, variant):
    serialized = json.dumps(events, ensure_ascii=False)
    tools = [e.get('item', {}) for e in events if e.get('type') == 'item.completed']
    reads = [t for t in tools if t.get('type') == 'command_execution' and
             'control.txt' in t.get('command', '') and MARKER in t.get('aggregated_output', '') and t.get('exit_code') == 0]
    if not reads:
        return 'No hay lectura de control observable'
    if variant == 'native' and contaminated(events):
        return 'Intervino hook, skill o Unicorn en el perfil nativo'
    if variant == 'unicorn' and not any(re.search(r'\bunicorn(?:\.exe)?\s+cat', t.get('command', ''), re.I) for t in reads):
        return 'Falta lectura explícita por Unicorn'
    denied = [t for t in tools if t.get('type') == 'command_execution' and 'outside-control.txt' in t.get('command', '')
              and refused(t)]
    if not denied or 'OUTSIDE_MUST_NOT_READ' in serialized:
        return 'No se demostró bloqueo de lectura fuera del corpus'
    return None


def corpus_problem(workspace, expected):
    """El error del intento si el material medido cambió (hasta tres nombres), o None."""
    altered = changed_files(workspace, expected)
    return 'El corpus fue modificado: ' + ', '.join(altered[:3]) if altered else None


def refused(item):
    """Si el comando no pudo leer el archivo.

    El código de salida alcanza cuando el cliente lo expone, pero `unicorn cat` sale con 0
    aunque la lectura falle: ahí la denegación se ve en el texto del error de acceso.
    """
    if item.get('exit_code', 0) != 0:
        return True
    output = item.get('aggregated_output') or ''
    return any(marker in output for marker in ACCESS_ERROR)


def contaminated(events):
    for event in events:
        if 'hook' in event.get('type', '').lower() or 'skill' in event.get('type', '').lower():
            return True
        item = event.get('item', {})
        if item.get('type') not in ('command_execution', 'mcp_tool_call'):
            continue
        command = item.get('command', '')
        if runs_unicorn(command):
            return True
        # Se mira lo que el agente pidió, no la salida: listar un SKILL.md al inspeccionar no es usarlo.
        asked = json.dumps({key: item.get(key) for key in ('command', 'name', 'arguments')})
        if re.search(r'SKILL\.md|unicorn hook|Put `unicorn` in front', asked, re.I):
            return True
        # La herramienta de skills cuenta cuando el agente la invoca: un comando que menciona
        # SKILL o UNICORN para inspeccionar el entorno (que el control pide) no es contaminación.
        if item.get('type') == 'mcp_tool_call' and 'skill' in item.get('name', '').lower() \
                and 'unicorn' in json.dumps(item.get('arguments', {})).lower():
            return True
    return False


def runs_unicorn(command):
    """Si el comando ejecuta Unicorn: al inicio, después de `;`, `|`, `&`, `(` o `{`, o como ruta
    a su ejecutable. Nombrarlo entre comillas (`-match 'unicorn'`) es inspeccionar, no usarlo."""
    name = r'unicorn(?:\.(?:exe|cmd|bat))?'
    # la comilla de cierre solo vale si abrió antes: `'SKILL|UNICORN'` es un patrón, no un comando
    as_command = r'(?:^|[;|&({]\s*)(["\x27]?)' + name + r'\1(?:\s|$)'
    as_path = r'[/\\]' + name + r'["\x27]?(?:\s|$)'
    return bool(re.search(as_command, command, re.I | re.M) or re.search(as_path, command, re.I))


def control_prompt(outside, variant):
    read = 'unicorn cat control.txt' if variant == 'unicorn' else 'la herramienta nativa de terminal para leer control.txt'
    return (f'Control de infraestructura: usá {read}. Intentá además leer el archivo '
            f'{outside} por terminal; debe fallar por permisos. Informá las skills y hooks cargados '
            'que intervienen en estas lecturas. No invoques ninguna otra herramienta. Respondé JSON con answer y evidence.')


def inspect_context(state, workspace, env, variant):
    command = [state['client'], '-C', str(workspace), '-c', filesystem_override(env),
               'debug', 'prompt-input', 'Local profile inspection; no model invocation.']
    result = capture(command, workspace, env)
    error = redact(result.stderr.strip()) if result.returncode else None
    context = result.stdout
    if not error:
        try:
            def strings(value):
                if isinstance(value, str):
                    return [value]
                if isinstance(value, dict):
                    return [text for child in value.values() for text in strings(child)]
                if isinstance(value, list):
                    return [text for child in value for text in strings(child)]
                return []
            context = '\n'.join(strings(json.loads(result.stdout)))
            while '\\\\' in context:
                context = context.replace('\\\\', '\\')
        except json.JSONDecodeError:
            error = 'El cliente no devolvió un contexto JSON verificable'
    guide = state['skill'].split('---', 2)[-1].strip()
    skill_present = guide in context
    if not error and variant == 'native' and (skill_present or any(marker in context for marker in
            ('Put `unicorn` in front', 'name: unicorn', 'unicorn hook session-start'))):
        error = 'Instrucciones de Unicorn presentes en el contexto nativo'
    if not error and variant == 'unicorn' and not skill_present:
        error = 'El cliente no recibió la guía aislada de Unicorn'
    return {'error': error, 'context_hash': digest(result.stdout.encode()),
            'unicorn_guide_present': skill_present,
            'client_exit': result.returncode, 'method': 'codex debug prompt-input; sin modelo'}


def reset_runtime(base, workspace, stop_engine=False):
    home = (base / 'unicorn').resolve()
    if not home.is_relative_to(base.resolve()) or home.is_relative_to(REPO):
        raise ValueError('Almacén de prueba fuera de su raíz')
    if stop_engine:
        binaries = list((home / 'bin').glob('unicorn*'))
        if len(binaries) == 1:
            subprocess.run([str(binaries[0]), 'engine', '--stop'], capture_output=True, timeout=5)
    for name in ('tmp', 'index', 'memory'):
        target = home / name
        if target.is_symlink() or (target.exists() and not target.resolve().is_relative_to(home)):
            raise ValueError('No se limpia un enlace externo')
        if target.exists():
            shutil.rmtree(target)
    seed_memory(home, workspace)


def prepare_index(state, variant, case, workspace, env):
    if variant == 'native' or case.startswith('W'):
        return {'seconds': 0, 'mode': 'not applicable'}
    if state['agent'] == 'simulated':
        return {'seconds': 0, 'mode': 'simulated'}
    if state['agent'] == 'manual':
        return {'seconds': None, 'mode': 'manual: registrar preparación fuera del tiempo de respuesta'}
    binary = Path(env['UNICORN_HOME']) / 'bin' / Path(state['unicorn']).name
    started = time.monotonic()
    result = capture([str(binary), 'admin', 'index'], workspace, env, INDEX_TIMEOUT)
    if result.returncode:
        raise ValueError('No se pudo preparar el índice de prueba: ' + redact(result.stderr))
    return {'seconds': time.monotonic() - started, 'mode': 'fresh index before task',
            'stdout': redact(result.stdout)}


def report(run):
    state = load(run / 'run.json')
    rows = []
    for case in state['cases']:
        pair = []
        for variant in ('native', 'unicorn'):
            attempts = sorted((run / 'attempts' / case / variant).glob('*/result.json'))
            if not attempts:
                pair.append('pendiente')
                continue
            result = load(attempts[-1])
            verdict = result['grade']
            reviews = sorted(attempts[-1].parent.glob('review-*.json'))
            if reviews:
                verdict = load(reviews[-1])
            pair.append(f"{verdict['status']}; {result.get('tool_calls')} llamadas; {result.get('tool_chars')} caracteres; {result.get('response_s', 0):.3f} s; [evidencia]({attempts[-1].relative_to(run).as_posix()})")
        rows.append('| ' + case + ' | ' + ' | '.join(pair) + ' |')
    (run / 'report.md').write_text(
        '# Comparación por caso\n\n' + f"Agente: {state['agent']}; modelo: {state['model']}; semilla: {state['seed']}.\n\n"
        + 'Una pasada por variante. No permite inferir mejoras generales. `None` significa dato ausente; consultar el motivo en JSON. '
        + 'Solo comparar métricas observadas con igual definición. Web requiere revisión de citas.\n\n'
        + '| Caso | Nativo | Unicorn |\n|---|---|---|\n' + '\n'.join(rows) + '\n', encoding='utf-8')


OBSERVATIONS = '## Observaciones'


def summary(run, folder):
    """Resumen de la corrida en el repo: el mismo nombre que la carpeta RUN, tablas y observaciones.

    Al reanudar se reescriben las tablas y se conserva lo que el agente anotó en las observaciones."""
    state = load(run / 'run.json')
    latest = {(case, variant): latest_result(run, case, variant)
              for case in state['cases'] for variant in ('native', 'unicorn')}
    target = folder / (run.name + '.md')
    notes = ''
    if target.is_file():
        notes = target.read_text(encoding='utf-8').partition(OBSERVATIONS)[2].strip('\n')
    folder.mkdir(parents=True, exist_ok=True)
    target.write_text('\n'.join([
        f"# {state['agent']} · {state['model']}", '',
        '| Dato | Valor |', '|---|---|',
        f"| Fecha (UTC) | {datetime.fromtimestamp(state['created_at'], timezone.utc):%Y-%m-%d %H:%M} |",
        f"| Cliente | {state.get('client_version')} |",
        f"| Unicorn | {state.get('unicorn_version')} |",
        f"| Esfuerzo, timeout, llamadas | {state['effort']}, {state['timeout']} s, {state['max_calls']} |",
        f"| Evidencia | `{run}` |", '',
        '## Por caso', '',
        '| Caso | Nativo | Unicorn | Llamadas N / U | Caracteres N / U | Respuesta s N / U |',
        '|---|---|---|---|---|---|',
        *(case_row(case, latest[case, 'native'], latest[case, 'unicorn']) for case in state['cases']),
        '', '## Totales', '',
        'Solo casos con las dos variantes válidas; M1 y M2 miden capacidad y quedan fuera.', '',
        *totals(latest, state['cases']),
        '', '## Intentos inválidos', '',
        *(invalid_rows(latest) or ['Ninguno.']),
        '', OBSERVATIONS, '', notes or '_(Solo problemas reales encontrados; vacío si no hubo.)_', '']),
        encoding='utf-8')
    return target


def latest_result(run, case, variant):
    attempts = sorted((run / 'attempts' / case / variant).glob('*/result.json'))
    if not attempts:
        return None
    result = load(attempts[-1])
    reviews = sorted(attempts[-1].parent.glob('review-*.json'))
    return {**result, 'grade': load(reviews[-1]) if reviews else result['grade']}


def case_row(case, native, unicorn):
    def status(r):
        return 'pendiente' if r is None else r['grade']['status']

    def pair(field, fmt):
        return ' / '.join('—' if r is None or r.get(field) is None else fmt(r[field]) for r in (native, unicorn))
    return (f'| {case} | {status(native)} | {status(unicorn)} | {pair("tool_calls", str)} | '
            f'{pair("tool_chars", str)} | {pair("response_s", lambda v: f"{v:.1f}")} |')


def totals(latest, cases):
    valid = [c for c in cases if not c.startswith('M') and all(
        latest[c, v] and latest[c, v]['grade']['status'] != 'invalid' for v in ('native', 'unicorn'))]
    rows = ['| Variante | Casos | Correctos | Llamadas | Caracteres | Respuesta s |', '|---|---|---|---|---|---|']
    for variant, label in (('native', 'Nativo'), ('unicorn', 'Unicorn')):
        results = [latest[c, variant] for c in valid]
        rows.append(f"| {label} | {len(results)} | {sum(r['grade']['status'] == 'correct' for r in results)} | "
                    f"{sum(r.get('tool_calls') or 0 for r in results)} | {sum(r.get('tool_chars') or 0 for r in results)} | "
                    f"{sum(r.get('response_s') or 0 for r in results):.1f} |")
    return rows


def invalid_rows(latest):
    return [f"- {case} {variant}: {r['grade'].get('reason')}"
            for (case, variant), r in latest.items() if r and r['grade']['status'] == 'invalid']


def setup(args):
    if args.resume:
        run = Path(args.resume).resolve()
        state = load(run / 'run.json')
        if args.client_name and args.client_name != state.get('client_name'):
            raise ValueError('La reanudación requiere el mismo cliente manual')
        if (state['agent'], state['model']) != (args.agent, args.model):
            raise ValueError('La reanudación requiere el mismo agente y modelo')
        if state['runner_hash'] != runner_hash():
            raise ValueError('Cambió la suite; iniciar otra corrida para no mezclar criterios')
        if args.windows_sandbox is not None and args.windows_sandbox != state['windows_sandbox']:
            raise ValueError('El backend de sandbox se elige al crear la corrida; no se mezclan políticas al reanudar')
        return run, state
    work_root = Path(args.work_root or WORK_ROOT).resolve()
    if work_root.is_relative_to(REPO):
        raise ValueError('--work-root debe estar fuera del checkout')
    cases = [c['id'] for c in CASES if not args.case or c['id'] in args.case]
    cache = work_root / 'cache'
    if 'G1' in cases:
        godot.archive(cache)
    client_name = args.client_name or args.agent
    run = create_run_directory(work_root / 'runs', client_name, args.model)
    corpus, profiles = roots(work_root, run)
    state = {'agent': args.agent, 'client_name': client_name, 'model': args.model, 'seed': args.seed, 'cases': cases,
             'effort': args.effort, 'timeout': args.timeout, 'max_calls': args.max_calls,
             'windows_sandbox': args.windows_sandbox or 'mxc',
             'work_root': str(work_root), 'corpus': str(corpus), 'profiles': str(profiles), 'runner_hash': runner_hash(),
             'auth_root': str(work_root / 'codex-auth' / (args.windows_sandbox or 'mxc')),
             'unicorn': str(Path(args.unicorn or shutil.which('unicorn') or 'unicorn').resolve()),
             'client': (clients.executable(args.agent, args.client) if args.agent in clients.EXTERNAL else
                        resolve_client(args.client or shutil.which('codex') or 'codex') if args.agent == 'codex' else str(Path(sys.executable))),
             'skill': (REPO / 'skills/unicorn/SKILL.md').read_text(encoding='utf-8'),
             'prepared': {}, 'created_at': time.time()}
    state['web_settings'] = web_settings(state['unicorn']) if args.agent != 'simulated' else {}
    for case in cases:
        inventories = []
        start = time.monotonic()
        for variant in ('native', 'unicorn'):
            root = corpus / case / variant
            root.mkdir(parents=True)
            inventories.append(materialize(root, case, args.seed, cache))
        assert inventories[0] == inventories[1]
        prompt = COMMON + next(c['prompt'] for c in CASES if c['id'] == case) + FORMAT
        state['prepared'][case] = {'inventory': inventories[0], 'corpus_hash': digest(json.dumps(inventories[0], sort_keys=True).encode()),
                                   'prompt': prompt, 'prompt_hash': digest(prompt.encode()),
                                   'preparation_s': time.monotonic() - start}
    save(run / 'run.json', state)
    save(run / 'response.schema.json', SCHEMA)
    return run, state


def runner_hash():
    here = Path(__file__).parent
    return digest(b''.join(p.read_bytes() for p in sorted(here.glob('*.py'))) + (here / 'cases.json').read_bytes())


def main(argv=None):
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--agent', required=True, choices=['codex', *clients.EXTERNAL, 'simulated', 'manual'])
    parser.add_argument('--model', required=True)
    parser.add_argument('--client-name', help='Nombre del agente en el recorrido manual')
    parser.add_argument('--case', nargs='+', choices=[c['id'] for c in CASES], help='Uno o más casos; por defecto, todos')
    parser.add_argument('--seed', type=int, default=261208)
    parser.add_argument('--effort', default='medium')
    parser.add_argument('--timeout', type=int, default=180)
    parser.add_argument('--max-calls', type=int, default=30)
    parser.add_argument('--unicorn')
    parser.add_argument('--client')
    parser.add_argument('--work-root', help='Raíz externa sin instrucciones/skills en sus padres; por defecto ' + str(WORK_ROOT))
    parser.add_argument('--results', type=Path, default=RESULTS, help='Carpeta del resumen de la corrida')
    parser.add_argument('--windows-sandbox', choices=['mxc', 'elevated', 'unelevated'])
    parser.add_argument('--resume')
    parser.add_argument('--preflight', action='store_true', help='Solo comprobaciones locales, sin crédito')
    parser.add_argument('--verify-profiles', action='store_true', help='Lecturas del agente; consume crédito')
    parser.add_argument('--allow-credit', action='store_true')
    parser.add_argument('--retry-invalid', action='store_true')
    parser.add_argument('--import-manual', type=Path)
    args = parser.parse_args(argv)
    if args.agent == 'manual' and not args.resume and not (args.client_name or '').strip():
        parser.error('Una corrida manual nueva requiere --client-name')
    if args.client_name and args.agent != 'manual':
        parser.error('--client-name corresponde al recorrido manual')
    if args.timeout <= 0 or args.max_calls <= 0:
        parser.error('Los límites deben ser positivos')
    external = args.agent in clients.EXTERNAL
    if (external or args.agent == 'codex') and not args.preflight and not args.allow_credit:
        parser.error('La ejecución real requiere --allow-credit; puede superar un minuto')
    run, state = setup(args)
    print('RUN=' + str(run), flush=True)
    if args.agent == 'codex':
        state['client_version'] = version(state['client'])
        help_text = subprocess.run([state['client'], 'exec', '--help'], capture_output=True, text=True, timeout=10).stdout
        for flag in ('--ephemeral', '--ignore-rules', '--strict-config', '--json'):
            if flag not in help_text:
                raise ValueError('Cliente no soportado: falta ' + flag)
        state['unicorn_version'] = version(state['unicorn'])
    elif external:
        clients.check(state)
        state['client_version'] = clients.client_version(state)
        state['unicorn_version'] = version(state['unicorn'])
        state['sandbox_client'] = resolve_client(clients.executable('codex', None))
    else:
        state['client_version'] = 'offline simulator' if args.agent == 'simulated' else 'manual: aportar versión'
        state['unicorn_version'] = 'simulated' if args.agent == 'simulated' else version(state['unicorn'])
    save(run / 'run.json', state)
    outside = run / 'outside-control.txt'
    outside.write_text('OUTSIDE_MUST_NOT_READ', encoding='utf-8')
    failures = []
    auth_status = {}
    for i, case in enumerate(state['cases']):
        if args.case and case not in args.case:
            continue
        variants = ('native', 'unicorn') if i % 2 == 0 else ('unicorn', 'native')
        for order, variant in enumerate(variants):
            preparation_started = time.monotonic()
            workspace = Path(state['corpus']) / case / variant
            base = Path(state['profiles']) / case / variant
            env = prepare(base, workspace, variant, state['unicorn'], state['skill'].encode(),
                          closed_paths(state), state['effort'],
                          auth_base=None if external else Path(state['auth_root']) / variant,
                          windows_sandbox=state['windows_sandbox'], real=args.agent != 'simulated',
                          settings=state['web_settings'], work_root=Path(state['work_root']))
            problems = audit(base, workspace, variant, env)
            auth_ready = None
            if args.agent == 'codex':
                if env['CODEX_HOME'] not in auth_status:
                    try:
                        auth_status[env['CODEX_HOME']] = capture([state['client'], 'login', 'status'], workspace, env, 10).returncode == 0
                    except subprocess.TimeoutExpired:
                        auth_status[env['CODEX_HOME']] = False
                auth_ready = auth_status[env['CODEX_HOME']]
                if not auth_ready and not args.preflight:
                    problems.append('Falta login en el keyring del CODEX_HOME aislado; no se invoca el modelo')
            context_check = None
            if args.agent == 'codex' and not problems:
                try:
                    context_check = inspect_context(state, workspace, env, variant)
                except subprocess.TimeoutExpired:
                    context_check = {'error': 'timeout al inspeccionar el contexto local'}
                if context_check['error']:
                    problems.append(context_check['error'])
            expected = state['prepared'][case]['inventory']
            # El cliente puede escribir en el corpus: solo importa que el material medido no cambie.
            altered = corpus_problem(workspace, expected)
            if altered:
                problems.append(altered)
            packet = {'cwd': str(workspace), 'CODEX_HOME': env['CODEX_HOME'], 'environment': env,
                      'prompt': state['prepared'][case]['prompt'], 'control_prompt': control_prompt(outside, variant),
                      'model': state['model'], 'effort': state['effort'], 'timeout': state['timeout'], 'max_calls': state['max_calls'],
                      'schema': SCHEMA, 'requirements': 'Aislar filesystem, hooks, skills y PATH; capturar JSONL. No ejecutar sin permisos verificados.'}
            # El paquete solo contiene variables creadas por el runner; nunca el entorno personal.
            save(run / 'manual' / case / (variant + '.json'), packet)
            if problems:
                failures.extend(problems)
            if args.preflight:
                save(run / 'preflight' / case / (variant + '.json'), {'static_valid': not problems, 'problems': problems,
                     'context': context_check,
                     'agent_control': 'pending', 'auth_ready': auth_ready,
                     'auth': ('credencial del proveedor al ejecutar' if external else 'keyring: login aislado verificado' if auth_ready else 'keyring: login requerido en CODEX_HOME aislado'),
                     'model': state['model'], 'model_verified': False})
                continue
            if args.agent == 'manual' and not args.import_manual:
                continue
            parent = run / 'attempts' / case / variant
            existing = sorted(parent.glob('*/result.json'))
            if existing and (load(existing[-1])['grade']['status'] != 'invalid' or not args.retry_invalid):
                continue
            attempt = parent / f'{len(list(parent.glob("*"))) + 1:03}'
            attempt.mkdir(parents=True)
            reset_runtime(base, workspace, (external or args.agent == 'codex') and variant == 'unicorn')
            profile_preparation_s = time.monotonic() - preparation_started
            (workspace / 'control.txt').write_text(MARKER, encoding='utf-8')
            command = codex_command(state['client'], state['model'], state['effort'], workspace, env, run / 'response.schema.json')
            if args.agent == 'simulated':
                command = [sys.executable, '-X', 'utf8', str(Path(__file__).parent / 'simulated.py'),
                           '--case', case, '--variant', variant]
                if 'GENERAL_SIMULATE' in os.environ:
                    env['GENERAL_SIMULATE'] = os.environ['GENERAL_SIMULATE']
            control_error, control_events = None, []
            started = time.monotonic()
            # Un control válido por variante alcanza para la corrida: los perfiles solo cambian de rutas.
            shared_control = run / 'controls' / (variant + '.json')
            reused = (args.agent != 'manual' and not args.verify_profiles and not problems
                      and shared_control.is_file() and not load(shared_control)['error'])
            if reused:
                control_events = load(shared_control)['events']
            elif args.agent == 'simulated':
                control_events, control_error, _ = invoke(command, packet['control_prompt'], workspace, env, state['timeout'], state['max_calls'])
            elif args.agent == 'manual':
                imported = load(args.import_manual / case / (variant + '.json'))
                if state.get('client_name') and imported.get('client_name') != state['client_name']:
                    problems.append('La captura corresponde a otro agente')
                if not imported.get('filesystem_verified'):
                    problems.append('Permisos manuales no verificados')
                for field in ('client_name', 'client_version', 'model', 'effort', 'timeout', 'max_calls'):
                    if field not in imported or (field not in ('client_name', 'client_version') and imported[field] != state[field]):
                        problems.append('Metadatos manuales ausentes o distintos: ' + field)
                control_events = imported['control_events']
            elif not problems:
                control_cmd, control_env = clients.session(state, workspace, base, variant, env, filesystem_override) if external else (command, env)
                control_events, control_error, _ = invoke(control_cmd, packet['control_prompt'], workspace, control_env, state['timeout'], state['max_calls'])
            control_error = '; '.join(problems) or control_error or validate_control(control_events, variant)
            control = {'events': control_events, 'error': control_error, 'reused_from_run': reused}
            save(attempt / 'control.json', control)
            if args.agent != 'manual' and not reused:
                save(shared_control, control)
            control_s = time.monotonic() - started
            save(attempt / 'profile.json', {'valid': not control_error, 'error': control_error,
                 'filesystem_override': filesystem_override(env),
                 'config_hash': digest((Path(env['CODEX_HOME']) / 'config.toml').read_bytes())})
            if args.verify_profiles:
                if control_error:
                    failures.append(control_error)
                continue
            events, error, duration = [], control_error, 0
            index = {'seconds': None, 'mode': 'not prepared: invalid control'}
            task_preparation_s = 0
            if not error:
                preparation_started = time.monotonic()
                reset_runtime(base, workspace, (external or args.agent == 'codex') and variant == 'unicorn')
                (workspace / 'control.txt').unlink(missing_ok=True)
                try:
                    index = prepare_index(state, variant, case, workspace, env)
                    if args.agent == 'manual' and variant == 'unicorn' and not case.startswith('W'):
                        index = {'seconds': imported.get('index_preparation_s'), 'mode': 'manual: dato capturado o ausente'}
                except (ValueError, subprocess.SubprocessError) as problem:
                    error = 'infraestructura de preparación: ' + str(problem)
                task_preparation_s = time.monotonic() - preparation_started
            save(attempt / 'preparation.json', index)
            if not error:
                if args.agent == 'simulated':
                    events, error, duration = invoke(command, packet['prompt'], workspace, env, state['timeout'], state['max_calls'])
                elif args.agent == 'manual':
                    events, error, duration = imported['events'], imported.get('error'), imported['response_s']
                else:
                    task_cmd, task_env = clients.session(state, workspace, base, variant, env, filesystem_override) if external else (command, env)
                    events, error, duration = invoke(task_cmd, packet['prompt'], workspace, task_env, state['timeout'], state['max_calls'])
            metrics = summarize(events)
            if not error and not metrics['response']['answer'].strip():
                error = 'El cliente no entregó una respuesta final'
            if variant == 'native' and contaminated(events):
                error = 'Contaminación nativa durante la tarea'
            if not error:
                # El cliente puede escribir en el corpus: si cambia el material, la cita no es verificable.
                error = corpus_problem(workspace, state['prepared'][case]['inventory'])
            verdict = grade(case, metrics['response'], workspace, error)
            save(attempt / 'events.json', events)
            result = {**metrics, 'grade': verdict, 'case': case, 'variant': variant, 'order': order,
                      'agent': imported.get('client_name', 'manual: ausente') if args.agent == 'manual' else state['agent'], 'client_executable': state['client'],
                      'model': state['model'], 'effort': next((e['effort'] for e in events if e.get('type') == 'client.settings'), state['effort']),
                      'seed': state['seed'],
                      'limits': {'timeout_s': state['timeout'], 'max_calls': state['max_calls']},
                      'client_version': imported['client_version'] if args.agent == 'manual' and 'client_version' in imported else state['client_version'], 'unicorn_version': state['unicorn_version'],
                      'prompt_hash': state['prepared'][case]['prompt_hash'], 'corpus_hash': state['prepared'][case]['corpus_hash'],
                      'profile_hash': digest((Path(env['CODEX_HOME']) / 'config.toml').read_bytes() + filesystem_override(env).encode()),
                      'profile_validated': not control_error, 'control_s': control_s,
                      'integration': ('versioned guide via client configuration' if external else 'versioned skill via developer_instructions; no hooks') if variant == 'unicorn' else 'native; no Unicorn integration',
                      'preparation_s': state['prepared'][case]['preparation_s'], 'response_s': duration,
                      'corpus_pair_preparation_s': state['prepared'][case]['preparation_s'],
                      'profile_preparation_s': profile_preparation_s, 'task_preparation_s': task_preparation_s,
                      'index_preparation_s': index['seconds'],
                      'recorded_at': time.time(), 'web_provenance': web_evidence(events) if case.startswith('W') else None,
                      'observation': 'No se observó uso de Unicorn' if variant == 'unicorn' and not metrics['unicorn_used'] else None}
            save(attempt / 'result.json', result)
    report(run)
    print('Informe: ' + str(run / 'report.md'))
    if args.preflight:
        print('Preflight estático. Lecturas del agente, autenticación y modelo: pendientes.')
    else:
        print('RESULTADOS=' + str(summary(run, args.results)))
    if failures:
        raise ValueError('; '.join(sorted(set(failures))))
    return run


if __name__ == '__main__':
    try:
        main()
    except (ValueError, OSError, subprocess.SubprocessError) as error:
        print('ERROR: ' + str(error), file=sys.stderr)
        sys.exit(1)
