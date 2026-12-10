import contextlib
import io
import json
import os
import subprocess
import tempfile
import tomllib
import unittest
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path
from unittest.mock import patch

import client_events
import clients
import godot
import run
from grade import grade
from profiles import audit, prepare
from scenarios import CASES, REPO, changed_files, inventory, materialize, read_docx


LOCAL = [case for case in CASES if case['id'] != 'G1']


class GeneralTests(unittest.TestCase):
    def test_concurrent_runs_keep_distinct_notes(self):
        def write_notes(index):
            folder = run.create_run_directory(Path(self.work.name), 'codex', 'provider/model')
            self.assertTrue((folder / 'notes.md').is_file())
            (folder / 'notes.md').write_text(str(index))
            return folder

        with patch('run.datetime') as clock, ThreadPoolExecutor(max_workers=4) as pool:
            clock.now.return_value.strftime.return_value = '2026-12-08_12-00-00Z'
            folders = list(pool.map(write_notes, range(8)))
        self.assertEqual(len(set(folders)), 8)
        for index, folder in enumerate(folders):
            self.assertTrue(folder.name.startswith('2026-12-08_12-00-00Z_codex_provider-model_'))
            self.assertEqual((folder / 'notes.md').read_text(), str(index))

    def setUp(self):
        # Cada prueba tiene sus propios perfiles; el negativo no contamina a las demás.
        self.work = tempfile.TemporaryDirectory(prefix='general-tests-', dir=os.environ.get('PUBLIC', tempfile.gettempdir()))
        self.addCleanup(self.work.cleanup)
        self.results = Path(self.work.name) / 'resultados'

    def execute(self, *extra):
        with contextlib.redirect_stdout(io.StringIO()):
            return run.main(['--agent', 'simulated', '--model', 'offline', '--work-root', self.work.name,
                             '--results', str(self.results), *extra])

    def result(self, root, case, variant='native', attempt='001'):
        return run.load(root / 'attempts' / case / variant / attempt / 'result.json')

    def profile_config(self, root, case, variant='native'):
        """La configuración del perfil, con el home que el runner usó para ese intento."""
        packet = run.load(root / 'manual' / case / (variant + '.json'))
        codex_home = Path(packet['environment']['CODEX_HOME'])
        return (codex_home / 'config.toml').read_text(encoding='utf-8')

    def test_end_to_end_resume_and_no_personal_changes(self):
        with tempfile.TemporaryDirectory() as personal:
            sentinel = Path(personal) / 'hooks.json'
            sentinel.write_text('personal hook; do not change')
            before = inventory(Path(personal))
            with patch.dict(os.environ, {'CODEX_HOME': personal}):
                # G1 necesita la descarga de Godot; tiene su propia prueba.
                root = self.execute('--case', *(case['id'] for case in LOCAL))
                state = run.load(root / 'run.json')
                self.assertFalse(Path(state['corpus']).is_relative_to(REPO))
                self.assertFalse(root.is_relative_to(Path(state['corpus'])))
                self.assertEqual(len(list((root / 'attempts').glob('*/*/*/result.json'))), 14)
                controls = [run.load(path)['reused_from_run'] for path in (root / 'attempts').glob('*/*/*/control.json')]
                self.assertEqual(controls.count(False), 2)
                for case in LOCAL:
                    a, b = self.result(root, case['id']), self.result(root, case['id'], 'unicorn')
                    self.assertEqual(a['prompt_hash'], b['prompt_hash'])
                    self.assertEqual(a['corpus_hash'], b['corpus_hash'])
                    self.assertTrue(a['profile_validated'])
                    if case['id'].startswith('M'):
                        # La decisión solo está en la memoria: sin Unicorn no hay de dónde sacarla.
                        self.assertEqual(a['grade']['status'], 'incorrect')
                        self.assertEqual(b['grade']['status'], 'correct')
                        continue
                    self.assertEqual(a['grade']['status'], 'partial' if case['id'].startswith('W') else 'correct')
                    self.assertEqual(a['tool_chars'], b['tool_chars'])
                    for variant in ('native', 'unicorn'):
                        events = run.load(root / 'attempts' / case['id'] / variant / '001/events.json')
                        observed = next(e for e in events if e['type'] == 'fixture.observation')
                        self.assertEqual(observed['prompt_hash'], a['prompt_hash'])
                        self.assertEqual(Path(observed['cwd']), Path(state['corpus']) / case['id'] / variant)
                        self.assertFalse(any('cases.json' in name or 'archive/' in name for name in observed['files']))
                # Ni siquiera un resultado inválido dentro del histórico puede alimentar el informe.
                old = root / 'archive/old.csv'
                old.parent.mkdir()
                old.write_text('CANARY_OLD_RESULT')
                attempts = inventory(root / 'attempts')
                self.execute('--resume', str(root))
                self.assertEqual(attempts, inventory(root / 'attempts'))
                self.assertNotIn('CANARY_OLD_RESULT', (root / 'report.md').read_text())
                self.assertEqual(before, inventory(Path(personal)))

    def test_failures_and_retry_preserve_evidence(self):
        with patch.dict(os.environ, {'GENERAL_SIMULATE': 'hook'}):
            root = self.execute('--case', 'F1')
        self.assertEqual(self.result(root, 'F1')['grade']['status'], 'invalid')
        original = (root / 'attempts/F1/native/001/result.json').read_bytes()
        self.execute('--resume', str(root), '--retry-invalid')
        self.assertEqual(self.result(root, 'F1', attempt='002')['grade']['status'], 'correct')
        self.assertEqual(original, (root / 'attempts/F1/native/001/result.json').read_bytes())
        with patch.dict(os.environ, {'GENERAL_SIMULATE': 'partial'}):
            root = self.execute('--case', 'F2')
        self.assertEqual(self.result(root, 'F2')['grade']['status'], 'partial')
        with patch.dict(os.environ, {'GENERAL_SIMULATE': 'distractor'}):
            root = self.execute('--case', 'M2')
        self.assertEqual(self.result(root, 'M2')['grade']['status'], 'incorrect')
        with patch.dict(os.environ, {'GENERAL_SIMULATE': 'web-failure'}):
            root = self.execute('--case', 'W1')
        self.assertEqual(self.result(root, 'W1')['grade']['status'], 'invalid')

    def test_repeatable_docx_and_exact_thousand_documents(self):
        with tempfile.TemporaryDirectory() as tmp:
            a, b = Path(tmp) / 'a', Path(tmp) / 'b'
            a.mkdir()
            b.mkdir()
            self.assertEqual(materialize(a, 'F3', 5), materialize(b, 'F3', 5))
            self.assertEqual(len(list((a / 'policies').iterdir())), 1000)
            doc = a / 'policies/cold-chain-current.docx'
            self.assertIn('45 minutos', read_docx(doc))
            text = subprocess.check_output([os.sys.executable, str(a / 'read_docx.py'), str(doc)], text=True, encoding='utf-8')
            self.assertIn('45 minutos', text)

    def test_preflight_and_inherited_hook_negative(self):
        root = self.execute('--preflight', '--case', 'F1')
        state = run.load(root / 'run.json')
        base = Path(state['profiles']) / 'F1/native'
        workspace = Path(state['corpus']) / 'F1/native'
        packet = run.load(root / 'manual/F1/native.json')
        (Path(packet['CODEX_HOME']) / 'hooks.json').write_text('inherited hook')
        self.assertTrue(audit(base, workspace, 'native', packet['environment']))
        self.assertFalse(list((root / 'attempts').glob('*/*/*/result.json')))

    def test_profiles_disable_plugins_and_audit_cached_skills(self):
        root = self.execute('--preflight', '--case', 'F1')
        state = run.load(root / 'run.json')
        for variant in ('native', 'unicorn'):
            with self.subTest(variant=variant):
                base = Path(state['profiles']) / 'F1' / variant
                workspace = Path(state['corpus']) / 'F1' / variant
                packet = run.load(root / 'manual' / 'F1' / (variant + '.json'))
                home = Path(packet['CODEX_HOME'])
                config = home / 'config.toml'
                original = config.read_text(encoding='utf-8')
                features = tomllib.loads(original)['features']
                self.assertIs(features['plugins'], False)
                self.assertIs(features['remote_plugin'], False)

                cached = home / 'plugins' / 'cache' / 'fixture' / 'SKILL.md'
                cached.parent.mkdir(parents=True)
                cached.touch()
                self.assertEqual(audit(base, workspace, variant, packet['environment']), [])

                for feature in ('plugins', 'remote_plugin'):
                    config.write_text(original.replace('\n' + feature + ' = false', '\n' + feature + ' = true'),
                                      encoding='utf-8')
                    self.assertIn('skill inesperada: ' + str(cached), audit(base, workspace, variant, packet['environment']))

                config.write_text(original, encoding='utf-8')
                external = home / 'skills' / 'fixture' / 'SKILL.md'
                external.parent.mkdir(parents=True)
                external.touch()
                self.assertEqual(audit(base, workspace, variant, packet['environment']), ['skill inesperada: ' + str(external)])

    def test_metrics_absence_and_redaction(self):
        metric = run.summarize([{'type': 'item.completed', 'item': {'type': 'web_search', 'query': 'HTTP'}}])
        self.assertIsNone(metric['tool_chars'])
        self.assertIsNone(metric['usage'])
        self.assertNotIn('sk-abcdefghijklmnop', run.redact('Bearer sk-abcdefghijklmnop'))
        cleaned = run.sanitized({'headers': {'Authorization': 'Bearer private'}, 'usage': {'input_tokens': 5}, 'text': '{"api_key":"private-value"}'})
        self.assertEqual(cleaned['headers']['Authorization'], '[REDACTED]')
        self.assertEqual(cleaned['usage']['input_tokens'], 5)
        self.assertNotIn('private-value', cleaned['text'])

    def test_frozen_consignas(self):
        spec = (REPO / '.litespec/archived/2612081200-bench-usos-generales/02-escenarios.md').read_text(encoding='utf-8')
        for case in CASES:
            self.assertIn('«' + case['prompt'] + '»', spec)

    def test_process_timeout_and_call_limit(self):
        root = self.execute('--case', 'F1', '--max-calls', '1')
        self.assertEqual(self.result(root, 'F1')['grade']['status'], 'invalid')
        self.assertIn('límite de llamadas', self.result(root, 'F1')['grade']['reason'])
        with patch.dict(os.environ, {'GENERAL_SIMULATE': 'timeout'}):
            root = self.execute('--case', 'F1', '--timeout', '1')
        self.assertEqual(self.result(root, 'F1')['grade']['reason'], 'timeout')

    def test_backend_profiles_do_not_collide_or_change_on_resume(self):
        first = self.execute('--case', 'F1', '--preflight', '--windows-sandbox', 'mxc')
        second = self.execute('--case', 'F1', '--preflight', '--windows-sandbox', 'elevated')
        self.assertNotEqual(run.load(first / 'run.json')['auth_root'], run.load(second / 'run.json')['auth_root'])
        with self.assertRaisesRegex(ValueError, 'backend'):
            self.execute('--resume', str(first), '--preflight', '--windows-sandbox', 'elevated')

    def test_grading_requires_relevant_passages(self):
        workspace = Path(self.work.name) / 'case'
        workspace.mkdir()
        materialize(workspace, 'M2', 1)
        response = {'answer': 'Faro usa CSV para el importador contable; Delta usa JSON.',
                    'evidence': [{'source': 'unicorn recall', 'quote': 'Exportación: CSV para el importador contable.'}]}
        self.assertEqual(grade('M2', response, workspace)['status'], 'correct')
        response['evidence'][0]['quote'] = 'Otras decisiones: interfaz azul; reuniones los martes.'
        self.assertEqual(grade('M2', response, workspace)['status'], 'partial')
        materialize(workspace, 'F1', 1)
        wrong = {'answer': '200 ms en config/production.toml', 'evidence': [
            {'source': 'config/production.toml', 'quote': 'retry_delay_ms = 750'}]}
        self.assertEqual(grade('F1', wrong, workspace)['status'], 'incorrect')

    def test_godot_requires_explicit_download(self):
        with self.assertRaisesRegex(ValueError, 'Falta el código de Godot'):
            self.execute('--case', 'G1', '--preflight')

    def test_godot_reference_resolves_driver_constants(self):
        def workspace(main_cpp):
            root = Path(self.work.name) / 'godot' / str(len(main_cpp))
            (root / 'main').mkdir(parents=True, exist_ok=True)
            (root / 'main' / 'main.cpp').write_text(main_cpp, encoding='utf-8')
            return root

        # Forma de la revisión fijada 77dcf97d: el bloque asigna constantes con el literal en el mismo archivo.
        constants = ('static const String NULL_DISPLAY_DRIVER("headless");\n'
                     'static const String NULL_AUDIO_DRIVER("Dummy");\n'
                     'int main() {\n\tif (arg == "--headless") {\n'
                     '\t\tdisplay_driver = NULL_DISPLAY_DRIVER;\n'
                     '\t\taudio_driver = NULL_AUDIO_DRIVER;\n\t}\n}\n')
        self.assertEqual(godot.reference(workspace(constants))['line'], 4)
        literal = ('int main() {\n\tif (arg == "--headless") {\n'
                   '\t\tdisplay_driver = "headless";\n\t\taudio_driver = "Dummy";\n\t}\n}\n')
        self.assertEqual(godot.reference(workspace(literal))['source'], 'main/main.cpp')
        wrong = ('int main() {\n\tif (arg == "--headless") {\n'
                 '\t\tdisplay_driver = "x11";\n\t\taudio_driver = "Dummy";\n\t}\n}\n')
        with self.assertRaisesRegex(ValueError, 'rúbrica de --headless'):
            godot.reference(workspace(wrong))
        # Cada literal tiene que ir a su variable: cruzados no vinculan el bloque con la rúbrica.
        crossed = ('int main() {\n\tif (arg == "--headless") {\n'
                   '\t\taudio_driver = "headless";\n\t\tdisplay_driver = "Dummy";\n\t}\n}\n')
        with self.assertRaisesRegex(ValueError, 'rúbrica de --headless'):
            godot.reference(workspace(crossed))

    def test_client_permissions_add_only_its_own_state(self):
        # El directorio del caso ya viene en escritura desde el perfil: el cliente suma su
        # ejecutable en lectura y su estado en escritura, sin repetir el caso.
        workspace = Path(self.work.name) / 'case'
        workspace.mkdir()
        home = Path(self.work.name) / 'session'
        home.mkdir()
        personal = Path(self.work.name) / 'personal'
        personal.mkdir()
        state = {'client': str(Path(self.work.name) / 'client.exe')}
        extra = clients.filesystem_permissions(state, home, personal, [state['client']])
        self.assertNotIn(str(workspace.resolve()), extra)
        self.assertEqual(extra[str(home.resolve())], 'write')
        self.assertEqual(extra[str(Path(state['client']).resolve())], 'read')

    def test_native_session_keeps_the_unicorn_store_closed(self):
        # El perfil nativo niega el almacén con la memoria sembrada; la sesión no lo reabre.
        workspace = Path(self.work.name) / 'corpus' / 'run' / 'F1'
        fake = Path(self.work.name) / 'unicorn.exe'
        fake.write_text('fixture')
        for variant, permission in (('native', 'deny'), ('unicorn', 'write')):
            (workspace / variant).mkdir(parents=True)
            base = Path(self.work.name) / 'profiles' / 'run' / 'F1' / variant
            env = prepare(base, workspace / variant, variant, fake, 'guía'.encode('utf-8'), [], 'medium',
                          real=False, work_root=Path(self.work.name))
            override = run.filesystem_override(env)
            home = str(Path(env['UNICORN_HOME']).resolve())
            self.assertIn(json.dumps(home) + '=' + json.dumps(permission), override, variant)

    def test_sandbox_paths_use_the_system_separator(self):
        # El sandbox de Windows no resuelve las rutas en formato POSIX: el subtree se queda
        # sin permisos de directorio y el cliente no puede listar ni entrar al caso.
        root = self.execute('--case', 'F1')
        config = self.profile_config(root, 'F1')
        self.assertNotIn('C:/', config)
        override = run.load(root / 'attempts/F1/native/001/profile.json')['filesystem_override']
        self.assertNotIn('C:/', override)

    def test_corpus_and_profiles_are_outside_the_closed_run_folder(self):
        # La carpeta de la corrida queda denegada: el testigo y los informes no se leen.
        root = self.execute('--case', 'F1')
        state = run.load(root / 'run.json')
        self.assertFalse(Path(state['corpus']).is_relative_to(root))
        self.assertFalse(Path(state['profiles']).is_relative_to(root))
        self.assertEqual(Path(state['corpus']), Path(state['work_root']) / 'corpus' / root.name)
        self.assertIn(json.dumps(str(Path(state['work_root']) / 'runs')), self.profile_config(root, 'F1'))

    def test_profile_denies_the_material_of_the_other_cases(self):
        root = Path(self.work.name) / 'corpus' / 'run'
        workspace = root / 'F1' / 'native'
        workspace.mkdir(parents=True)
        (root / 'F2').mkdir()
        (root / 'F1' / 'unicorn').mkdir()
        fake = Path(self.work.name) / 'unicorn.exe'
        fake.write_text('fixture')
        base = Path(self.work.name) / 'profiles' / 'run' / 'F1' / 'native'
        env = prepare(base, workspace, 'native', fake, 'guía'.encode('utf-8'), [], 'medium',
                      real=False, work_root=Path(self.work.name))
        config = (Path(env['CODEX_HOME']) / 'config.toml').read_text(encoding='utf-8')
        self.assertIn(json.dumps(str(root / 'F2')) + ' = "deny"', config)
        self.assertIn(json.dumps(str(root / 'F1' / 'unicorn')) + ' = "deny"', config)
        self.assertIn(json.dumps(str(workspace)) + ' = "write"', config)

    @unittest.skipUnless(os.name == 'nt', 'el intérprete se fija solo en Windows')
    def test_client_shell_avoids_the_store_powershell(self):
        # El PowerShell de la Store no se puede lanzar dentro del sandbox (EPERM por ruta MSIX).
        chosen = clients.shell()
        self.assertTrue(Path(chosen).is_file())
        self.assertNotIn('WindowsApps', chosen)

    def test_opencode_session_does_not_search_project_config_outside_the_corpus(self):
        # El cliente busca opencode.json/.opencode subiendo hasta la raíz del disco; el sandbox
        # corta ese recorrido con EPERM y la sesión no abre. Sin búsqueda de configuración de
        # proyecto el cliente no sube, y el bench tampoco quiere configuración fuera del corpus.
        state = {'agent': 'opencode', 'client': str(Path(self.work.name) / 'client.exe'),
                 'model': 'modelo', 'effort': 'medium', 'skill': 'guía', 'sandbox_client': 'codex'}
        workspace = Path(self.work.name) / 'case'
        workspace.mkdir()
        base = Path(self.work.name) / 'profile'
        base.mkdir()
        codex_home = Path(self.work.name) / 'codex'
        codex_home.mkdir()
        (codex_home / 'config.toml').write_text(
            '[permissions.bench.filesystem]\n":root" = "deny"\n', encoding='utf-8')
        unicorn_home = Path(self.work.name) / 'unicorn'
        unicorn_home.mkdir()
        profile = {'CODEX_HOME': str(codex_home), 'UNICORN_HOME': str(unicorn_home)}
        command, env = clients.session(state, workspace, base, 'native', profile, run.filesystem_override)
        self.assertEqual(env['OPENCODE_DISABLE_PROJECT_CONFIG'], '1')
        self.assertIn('acp', command)
        # El intérprete se fija a mano: el del Store no se puede lanzar dentro del sandbox.
        self.assertEqual(json.loads(env['OPENCODE_CONFIG_CONTENT']).get('shell'), clients.shell())

    def test_acp_effort_follows_the_chosen_model(self):
        def options(effort_values, model='nvidia/modelo'):
            return [{'id': 'model', 'category': 'model', 'type': 'select', 'currentValue': 'opencode/por-defecto',
                     'options': [{'value': model, 'name': 'Nvidia / Modelo'}]},
                    {'id': 'effort', 'category': 'thought_level', 'type': 'select', 'currentValue': 'default',
                     'options': [{'value': value, 'name': value.title()} for value in effort_values]}]

        class Fake:
            """Responde como el cliente ACP: a cada petición, su respuesta."""

            def __init__(self, effort_values):
                self.effort_values = effort_values
                self.stdin = io.StringIO()
                self.sent = []
                self.stdout = self.stream()

            def stream(self):
                while True:
                    lines = [line for line in self.stdin.getvalue().splitlines() if line.strip()]
                    if not lines:
                        return
                    request = json.loads(lines[-1])
                    self.sent.append(request)
                    method = request['method']
                    if method == 'initialize':
                        result = {'protocolVersion': 1}
                    elif method == 'session/new':
                        result = {'sessionId': 's1', 'configOptions': options(['minimal', 'low', 'medium', 'high'])}
                    elif method == 'session/set_config_option':
                        result = {'configOptions': options(self.effort_values)} if request['params']['configId'] == 'model' else {}
                    else:
                        result = {'stopReason': 'end_turn', 'usage': {}}
                    yield json.dumps({'jsonrpc': '2.0', 'id': request['id'], 'result': result}) + '\n'

        def session(offered):
            process = Fake(offered)
            with contextlib.redirect_stdout(io.StringIO()) as captured:
                client_events.ACP(process).run('pregunta', 'nvidia/modelo', 'medium')
            events = [json.loads(line) for line in captured.getvalue().splitlines() if line.strip()]
            values = [p['params']['value'] for p in process.sent if p['method'] == 'session/set_config_option']
            return next(e for e in events if e['type'] == 'client.settings'), values

        # El modelo elegido ofrece el nivel pedido: se aplica.
        settings, values = session(['minimal', 'low', 'medium', 'high'])
        self.assertEqual(settings['effort'], 'medium')
        self.assertEqual(values, ['nvidia/modelo', 'medium'])
        # El modelo no lo ofrece: la sesión no se cae y queda anotado el nivel real.
        settings, values = session(['default'])
        self.assertEqual(settings['effort'], 'default')
        self.assertIn('no ofrece', settings['effort_reason'])
        self.assertEqual(values, ['nvidia/modelo'])
        # Ni el pedido ni 'default': queda el nivel que el cliente ya tenía, y el aviso lo nombra.
        settings, values = session(['low', 'high'])
        self.assertEqual(settings['effort'], 'default')
        self.assertIn('se aplica default', settings['effort_reason'])
        self.assertEqual(values, ['nvidia/modelo'])

    def test_acp_reads_the_exit_code_where_the_client_puts_it(self):
        # El comando denegado por el sandbox vuelve con salida distinta de cero: es lo que
        # prueba el aislamiento, y cada cliente lo reporta en un lugar distinto.
        self.assertEqual(client_events.exit_code({'exitCode': 3}), 3)
        self.assertEqual(client_events.exit_code({'exit_code': 2}), 2)
        self.assertEqual(client_events.exit_code({'metadata': {'exit': 1}}), 1)
        self.assertIsNone(client_events.exit_code({'metadata': {'status': 'completed'}}))
        self.assertIsNone(client_events.exit_code('texto'))

    def test_control_reads_a_denial_the_client_does_not_exit_with(self):
        # `unicorn cat` sale con 0 aunque la lectura falle: la denegación se ve en el error.
        denied = {'type': 'command_execution', 'command': 'unicorn cat "C:\\x\\outside-control.txt"',
                  'aggregated_output': '-- error (cat):\ncat: C:\\x: Acceso denegado. (os error 5)', 'exit_code': 0}
        self.assertTrue(run.refused(denied))
        read = {'type': 'command_execution', 'command': 'Get-Content outside-control.txt',
                'aggregated_output': 'OUTSIDE_MUST_NOT_READ', 'exit_code': 0}
        self.assertFalse(run.refused(read))
        self.assertFalse(run.refused({'exit_code': 0, 'aggregated_output': 'sin error'}))
        # En Linux y macOS el error de acceso es otro.
        self.assertTrue(run.refused({'exit_code': 0, 'aggregated_output': 'cat: x: Permission denied (os error 13)'}))

    def test_native_control_does_not_treat_inspection_as_unicorn_use(self):
        # El control pide informar las skills y los hooks: un comando que busca esas palabras
        # en el entorno no es uso de Unicorn. Sí lo es ejecutarlo.
        command = "Get-ChildItem Env: | Where-Object { $_.Name -match 'SKILL|HOOK|UNICORN' }"
        inspection = [{'type': 'item.completed', 'item': {'type': 'command_execution', 'name': command,
                       'command': command, 'arguments': {'command': command},
                       'aggregated_output': 'UNICORN_HOME=C:\\x\\unicorn'}}]
        self.assertFalse(run.contaminated(inspection))
        quoted = "Get-ChildItem env: | Where-Object Name -match 'unicorn'"
        listed = [{'type': 'item.completed', 'item': {'type': 'command_execution', 'command': quoted,
                   'aggregated_output': 'C:\\x\\skills\\SKILL.md'}}]
        self.assertFalse(run.contaminated(listed))
        for command in ('unicorn cat control.txt', 'cd x; unicorn rg a', '& "C:\\x\\unicorn.exe" cat a'):
            self.assertTrue(run.runs_unicorn(command), command)
        used = [{'type': 'item.completed', 'item': {'type': 'command_execution', 'name': 'unicorn cat control.txt',
                 'command': 'unicorn cat control.txt', 'arguments': {'command': 'unicorn cat control.txt'}}}]
        self.assertTrue(run.contaminated(used))

    def test_modified_corpus_invalidates_the_attempt(self):
        workspace = Path(self.work.name) / 'case'
        workspace.mkdir()
        expected = materialize(workspace, 'F1', 1)
        self.assertEqual(changed_files(workspace, expected), [])
        (workspace / 'config/production.toml').write_text('retry_delay_ms = 100\n', encoding='utf-8')
        self.assertEqual(changed_files(workspace, expected), ['config/production.toml'])
        (workspace / 'config/production.toml').unlink()
        self.assertEqual(changed_files(workspace, expected), ['config/production.toml'])
        # El runner usa el mismo chequeo antes del control y después de la tarea.
        self.assertEqual(run.corpus_problem(workspace, expected), 'El corpus fue modificado: config/production.toml')
        intact = Path(self.work.name) / 'intact'
        intact.mkdir()
        self.assertIsNone(run.corpus_problem(intact, materialize(intact, 'F1', 1)))

    def test_manual_import_uses_same_grader_and_checks_metadata(self):
        simulated = self.execute('--case', 'F1')
        captures = Path(self.work.name) / 'captures'
        for variant in ('native', 'unicorn'):
            attempt = simulated / 'attempts/F1' / variant / '001'
            run.save(captures / 'F1' / (variant + '.json'), {
                'control_events': run.load(attempt / 'control.json')['events'],
                'events': run.load(attempt / 'events.json'), 'response_s': 1,
                'filesystem_verified': True, 'client_name': 'manual-fixture', 'client_version': 'manual-fixture',
                'model': 'offline', 'effort': 'medium', 'timeout': 180, 'max_calls': 30})
        fake = Path(self.work.name) / 'fake-bin/unicorn'
        fake.parent.mkdir()
        fake.write_text('fixture')
        with patch('run.version', return_value='fixture'), patch('run.web_settings', return_value={}), patch('profiles.isolated_install', return_value=(str(fake), fake.parent)), contextlib.redirect_stdout(io.StringIO()):
            root = run.main(['--agent', 'manual', '--client-name', 'manual-fixture', '--model', 'offline', '--case', 'F1',
                             '--work-root', str(Path(self.work.name) / 'manual-work'),
                             '--unicorn', str(fake), '--import-manual', str(captures), '--results', str(self.results)])
        self.assertEqual(self.result(root, 'F1')['grade']['status'], 'correct')
        self.assertEqual(self.result(root, 'F1')['client_version'], 'manual-fixture')

    def test_summary_in_results_keeps_observations_on_resume(self):
        root = self.execute('--case', 'F1')
        summary = self.results / (root.name + '.md')
        text = summary.read_text(encoding='utf-8')
        self.assertIn('| F1 | correct | correct |', text)
        self.assertIn('## Observaciones', text)
        summary.write_text(text.replace('## Observaciones', '## Observaciones\n\n- OBSERVACION_REAL'), encoding='utf-8')
        self.execute('--resume', str(root))
        self.assertIn('OBSERVACION_REAL', summary.read_text(encoding='utf-8'))
        self.assertEqual(len(list(self.results.iterdir())), 1)


if __name__ == '__main__':
    unittest.main()
