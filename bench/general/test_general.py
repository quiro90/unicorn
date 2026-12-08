import contextlib
import io
import os
import subprocess
import tempfile
import unittest
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path
from unittest.mock import patch

import run
from grade import grade
from profiles import audit
from scenarios import CASES, REPO, inventory, materialize, read_docx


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

    def execute(self, *extra):
        with contextlib.redirect_stdout(io.StringIO()):
            return run.main(['--agent', 'simulated', '--model', 'offline', '--work-root', self.work.name, *extra])

    def result(self, root, case, variant='native', attempt='001'):
        return run.load(root / 'attempts' / case / variant / attempt / 'result.json')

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
                             '--unicorn', str(fake), '--import-manual', str(captures)])
        self.assertEqual(self.result(root, 'F1')['grade']['status'], 'correct')
        self.assertEqual(self.result(root, 'F1')['client_version'], 'manual-fixture')


if __name__ == '__main__':
    unittest.main()
