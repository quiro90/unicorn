import contextlib
import io
import os
import subprocess
import tempfile
import unittest
from pathlib import Path
from unittest.mock import patch

import run
from profiles import audit
from scenarios import CASES, REPO, inventory, materialize, read_docx


class GeneralTests(unittest.TestCase):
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
                root = self.execute()
                state = run.load(root / 'run.json')
                self.assertFalse(Path(state['corpus']).is_relative_to(REPO))
                self.assertFalse(root.is_relative_to(Path(state['corpus'])))
                self.assertEqual(len(list((root / 'attempts').glob('*/*/*/result.json'))), 14)
                for case in CASES:
                    a, b = self.result(root, case['id']), self.result(root, case['id'], 'unicorn')
                    self.assertEqual(a['prompt_hash'], b['prompt_hash'])
                    self.assertEqual(a['corpus_hash'], b['corpus_hash'])
                    self.assertTrue(a['profile_validated'])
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

    def test_frozen_consignas(self):
        spec = (REPO / '.litespec/specs/261208-bench-usos-generales/02-escenarios.md').read_text(encoding='utf-8')
        for case in CASES:
            self.assertIn('«' + case['prompt'] + '»', spec)

    def test_process_timeout_and_call_limit(self):
        root = self.execute('--case', 'F1', '--max-calls', '1')
        self.assertEqual(self.result(root, 'F1')['grade']['status'], 'invalid')
        self.assertIn('límite de llamadas', self.result(root, 'F1')['grade']['reason'])
        with patch.dict(os.environ, {'GENERAL_SIMULATE': 'timeout'}):
            root = self.execute('--case', 'F1', '--timeout', '1')
        self.assertEqual(self.result(root, 'F1')['grade']['reason'], 'timeout')


if __name__ == '__main__':
    unittest.main()
