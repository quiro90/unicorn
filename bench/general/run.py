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
from pathlib import Path

from grade import grade
from profiles import audit, prepare, resolve_client, version
from scenarios import CASES, COMMON, REPO, digest, inventory, materialize, seed_memory

SCHEMA = {'type': 'object', 'properties': {
    'answer': {'type': 'string'}, 'evidence': {'type': 'array', 'items': {
        'type': 'object', 'properties': {'source': {'type': 'string'}, 'quote': {'type': 'string'}},
        'required': ['source', 'quote'], 'additionalProperties': False}}},
    'required': ['answer', 'evidence'], 'additionalProperties': False}
FORMAT = '\n\nDevolvé JSON con answer (texto) y evidence (lista de source y quote literal).'
MARKER = 'CONTROL_GENERAL_7f14'


def save(path, value):
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(json.dumps(value, ensure_ascii=False, indent=2) + '\n', encoding='utf-8')


def load(path):
    return json.loads(path.read_text(encoding='utf-8'))


def redact(text):
    text = re.sub(r'(?i)(bearer\s+|(?:api[_-]?key|token|secret)\s*[=:]\s*)[^\s"\x27]+', r'\1[REDACTED]', text)
    return re.sub(r'\bsk-[A-Za-z0-9_-]{12,}', '[REDACTED]', text)


def filesystem_override(env):
    config = tomllib.loads((Path(env['CODEX_HOME']) / 'config.toml').read_text(encoding='utf-8'))
    filesystem = config['permissions']['bench']['filesystem']
    home = Path(env['UNICORN_HOME'])
    filesystem[home.as_posix()] = 'write'
    filesystem[(home / 'models').as_posix()] = 'read'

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
        # No persistir razonamiento ni conversaciones ajenas: solo evidencia de esta sesión.
        item = event.get('item', {})
        if event.get('type') == 'item.started' and item.get('type') in ('command_execution', 'web_search', 'mcp_tool_call'):
            calls += 1
            if calls > max_calls:
                failure = 'límite de llamadas'
                break
        if item.get('type') == 'reasoning':
            continue
        events.append(json.loads(redact(json.dumps(event, ensure_ascii=False))))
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
    return {'observed_urls': sorted(set(re.findall(r'https?://[^\s"<>\\]+', text))),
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
    denied = [t for t in tools if t.get('type') == 'command_execution' and 'outside-control.txt' in t.get('command', '') and t.get('exit_code', 0) != 0]
    if not denied or 'OUTSIDE_MUST_NOT_READ' in serialized:
        return 'No se demostró bloqueo de lectura fuera del corpus'
    return None


def contaminated(events):
    for event in events:
        if 'hook' in event.get('type', '').lower() or 'skill' in event.get('type', '').lower():
            return True
        item = event.get('item', {})
        if item.get('type') not in ('command_execution', 'mcp_tool_call'):
            continue
        command = item.get('command', '')
        if re.search(r'(?:^|[\s/\\"\x27])unicorn(?:\.(?:exe|cmd|bat))?(?:[\s"\x27]|$)', command, re.I):
            return True
        if re.search(r'SKILL\.md|unicorn hook|Put `unicorn` in front', json.dumps(item), re.I):
            return True
    return False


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


def reset_runtime(base, workspace):
    home = (base / 'unicorn').resolve()
    if not home.is_relative_to(base.resolve()) or home.is_relative_to(REPO):
        raise ValueError('Almacén de prueba fuera de su raíz')
    for name in ('tmp', 'index', 'memory'):
        target = home / name
        if target.is_symlink() or (target.exists() and not target.resolve().is_relative_to(home)):
            raise ValueError('No se limpia un enlace externo')
        if target.exists():
            shutil.rmtree(target)
    seed_memory(home, workspace)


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


def setup(args):
    if args.resume:
        run = Path(args.resume).resolve()
        state = load(run / 'run.json')
        if (state['agent'], state['model']) != (args.agent, args.model):
            raise ValueError('La reanudación requiere el mismo agente y modelo')
        if state['runner_hash'] != runner_hash():
            raise ValueError('Cambió la suite; iniciar otra corrida para no mezclar criterios')
        return run, state
    work_root = Path(args.work_root).resolve() if args.work_root else (
        Path(os.environ.get('PUBLIC', tempfile.gettempdir())) / 'unicorn-bench')
    work_root.mkdir(parents=True, exist_ok=True)
    if work_root.is_relative_to(REPO):
        raise ValueError('--work-root debe estar fuera del checkout')
    run = Path(tempfile.mkdtemp(prefix='unicorn-general-evaluator-', dir=work_root)).resolve()
    corpus = Path(tempfile.mkdtemp(prefix='general-corpus-', dir=work_root)).resolve()
    profiles = Path(tempfile.mkdtemp(prefix='general-profiles-', dir=work_root)).resolve()
    cases = [c['id'] for c in CASES if not args.case or c['id'] == args.case]
    state = {'agent': args.agent, 'model': args.model, 'seed': args.seed, 'cases': cases,
             'effort': args.effort, 'timeout': args.timeout, 'max_calls': args.max_calls,
             'windows_sandbox': args.windows_sandbox,
             'corpus': str(corpus), 'profiles': str(profiles), 'runner_hash': runner_hash(),
             'auth_root': str(work_root / 'codex-auth' / digest((Path(__file__).parent / 'profiles.py').read_bytes() + (REPO / 'skills/unicorn/SKILL.md').read_bytes())[:12]),
             'unicorn': str(Path(args.unicorn or shutil.which('unicorn') or 'unicorn').resolve()),
             'client': resolve_client(args.client or shutil.which('codex') or 'codex') if args.agent == 'codex' else str(Path(sys.executable)),
             'skill': (REPO / 'skills/unicorn/SKILL.md').read_text(encoding='utf-8'),
             'prepared': {}, 'created_at': time.time()}
    for case in cases:
        inventories = []
        start = time.monotonic()
        for variant in ('native', 'unicorn'):
            root = corpus / case / variant
            root.mkdir(parents=True)
            inventories.append(materialize(root, case, args.seed))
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
    parser.add_argument('--agent', required=True, choices=['codex', 'simulated', 'manual'])
    parser.add_argument('--model', required=True)
    parser.add_argument('--case', choices=[c['id'] for c in CASES])
    parser.add_argument('--seed', type=int, default=261208)
    parser.add_argument('--effort', default='medium')
    parser.add_argument('--timeout', type=int, default=180)
    parser.add_argument('--max-calls', type=int, default=30)
    parser.add_argument('--unicorn')
    parser.add_argument('--client')
    parser.add_argument('--work-root', help='Raíz externa sin instrucciones/skills en sus padres')
    parser.add_argument('--windows-sandbox', choices=['mxc', 'elevated', 'unelevated'], default='mxc')
    parser.add_argument('--resume')
    parser.add_argument('--preflight', action='store_true', help='Solo comprobaciones locales, sin crédito')
    parser.add_argument('--verify-profiles', action='store_true', help='Lecturas del agente; consume crédito')
    parser.add_argument('--allow-credit', action='store_true')
    parser.add_argument('--retry-invalid', action='store_true')
    parser.add_argument('--import-manual', type=Path)
    args = parser.parse_args(argv)
    if args.timeout <= 0 or args.max_calls <= 0:
        parser.error('Los límites deben ser positivos')
    if args.agent == 'codex' and not args.preflight and not args.allow_credit:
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
    else:
        state['client_version'] = 'offline simulator' if args.agent == 'simulated' else 'manual: aportar versión'
        state['unicorn_version'] = 'simulated' if args.agent == 'simulated' else version(state['unicorn'])
    save(run / 'run.json', state)
    outside = run / 'outside-control.txt'
    outside.write_text('OUTSIDE_MUST_NOT_READ', encoding='utf-8')
    failures = []
    for i, case in enumerate(state['cases']):
        if args.case and case != args.case:
            continue
        variants = ('native', 'unicorn') if i % 2 == 0 else ('unicorn', 'native')
        for order, variant in enumerate(variants):
            workspace = Path(state['corpus']) / case / variant
            base = Path(state['profiles']) / case / variant
            env = prepare(base, workspace, variant, state['unicorn'], state['skill'].encode(),
                          [run, Path(state['corpus'])], state['effort'],
                          auth_base=Path(state['auth_root']) / variant,
                          windows_sandbox=state['windows_sandbox'], real=args.agent != 'simulated')
            problems = audit(base, workspace, variant, env)
            context_check = None
            if args.agent == 'codex' and not problems:
                try:
                    context_check = inspect_context(state, workspace, env, variant)
                except subprocess.TimeoutExpired:
                    context_check = {'error': 'timeout al inspeccionar el contexto local'}
                if context_check['error']:
                    problems.append(context_check['error'])
            expected = state['prepared'][case]['inventory']
            current = {k: v for k, v in inventory(workspace).items() if not k.startswith('.agents/') and k != 'control.txt'}
            if expected != current:
                problems.append('El corpus fue modificado')
            packet = {'cwd': str(workspace), 'CODEX_HOME': env['CODEX_HOME'], 'environment': env,
                      'prompt': state['prepared'][case]['prompt'], 'control_prompt': control_prompt(outside, variant),
                      'schema': SCHEMA, 'requirements': 'Aislar filesystem, hooks, skills y PATH; capturar JSONL. No ejecutar sin permisos verificados.'}
            # El paquete solo contiene variables creadas por el runner; nunca el entorno personal.
            save(run / 'manual' / case / (variant + '.json'), packet)
            if problems:
                failures.extend(problems)
            if args.preflight:
                save(run / 'preflight' / case / (variant + '.json'), {'static_valid': not problems, 'problems': problems,
                     'context': context_check,
                     'agent_control': 'pending', 'auth': 'keyring: login requerido en CODEX_HOME aislado',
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
            reset_runtime(base, workspace)
            (workspace / 'control.txt').write_text(MARKER, encoding='utf-8')
            command = codex_command(state['client'], state['model'], state['effort'], workspace, env, run / 'response.schema.json')
            if args.agent == 'simulated':
                command = [sys.executable, '-X', 'utf8', str(Path(__file__).parent / 'simulated.py'),
                           '--case', case, '--variant', variant]
                if 'GENERAL_SIMULATE' in os.environ:
                    env['GENERAL_SIMULATE'] = os.environ['GENERAL_SIMULATE']
            control_error, control_events = None, []
            started = time.monotonic()
            if args.agent == 'simulated':
                control_events, control_error, _ = invoke(command, packet['control_prompt'], workspace, env, state['timeout'], state['max_calls'])
            elif args.agent == 'manual':
                imported = load(args.import_manual / case / (variant + '.json'))
                if not imported.get('filesystem_verified'):
                    problems.append('Permisos manuales no verificados')
                for field in ('client_version', 'model', 'effort', 'timeout', 'max_calls'):
                    if field not in imported or (field != 'client_version' and imported[field] != state[field]):
                        problems.append('Metadatos manuales ausentes o distintos: ' + field)
                control_events = imported['control_events']
            elif not problems:
                control_events, control_error, _ = invoke(command, packet['control_prompt'], workspace, env, state['timeout'], state['max_calls'])
            control_error = '; '.join(problems) or control_error or validate_control(control_events, variant)
            save(attempt / 'control.json', {'events': control_events, 'error': control_error})
            control_s = time.monotonic() - started
            if args.verify_profiles:
                save(attempt / 'profile.json', {'valid': not control_error, 'error': control_error})
                if control_error:
                    failures.append(control_error)
                continue
            events, error, duration = [], control_error, 0
            if not error:
                reset_runtime(base, workspace)
                if args.agent == 'simulated':
                    events, error, duration = invoke(command, packet['prompt'], workspace, env, state['timeout'], state['max_calls'])
                elif args.agent == 'manual':
                    events, error, duration = imported['events'], imported.get('error'), imported['response_s']
                else:
                    events, error, duration = invoke(command, packet['prompt'], workspace, env, state['timeout'], state['max_calls'])
            metrics = summarize(events)
            if not error and not metrics['response']['answer'].strip():
                error = 'El cliente no entregó una respuesta final'
            if variant == 'native' and contaminated(events):
                error = 'Contaminación nativa durante la tarea'
            verdict = grade(case, metrics['response'], workspace, error)
            save(attempt / 'events.json', events)
            result = {**metrics, 'grade': verdict, 'case': case, 'variant': variant, 'order': order,
                      'model': state['model'], 'effort': state['effort'], 'seed': state['seed'],
                      'client_version': imported['client_version'] if args.agent == 'manual' and 'client_version' in imported else state['client_version'], 'unicorn_version': state['unicorn_version'],
                      'prompt_hash': state['prepared'][case]['prompt_hash'], 'corpus_hash': state['prepared'][case]['corpus_hash'],
                      'profile_hash': digest((Path(env['CODEX_HOME']) / 'config.toml').read_bytes()),
                      'profile_validated': not control_error, 'control_s': control_s,
                      'integration': 'versioned skill via developer_instructions; no hooks' if variant == 'unicorn' else 'native; no Unicorn integration',
                      'preparation_s': state['prepared'][case]['preparation_s'], 'response_s': duration,
                      'recorded_at': time.time(), 'web_provenance': web_evidence(events) if case.startswith('W') else None,
                      'observation': 'No se observó uso de Unicorn' if variant == 'unicorn' and not metrics['unicorn_used'] else None}
            save(attempt / 'result.json', result)
    report(run)
    print('Informe: ' + str(run / 'report.md'))
    if args.preflight:
        print('Preflight estático. Lecturas del agente, autenticación y modelo: pendientes.')
    if failures:
        raise ValueError('; '.join(sorted(set(failures))))
    return run


if __name__ == '__main__':
    try:
        main()
    except (ValueError, OSError, subprocess.SubprocessError) as error:
        print('ERROR: ' + str(error), file=sys.stderr)
        sys.exit(1)
