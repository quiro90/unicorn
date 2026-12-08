import json
import tempfile
import unittest
from pathlib import Path

from clean import clean


class CleanupTest(unittest.TestCase):
    def test_only_remove_selected_temporaries(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp).resolve()
            name = '2026-12-08_12-00-00Z_codex_model_abc'
            run, corpus, profiles, auth = [root / item for item in (
                name, name + '-corpus', name + '-profiles', 'codex-auth')]
            for folder in (run, corpus, profiles, auth):
                folder.mkdir()
            report = run / 'report.md'
            report.write_text('evidence')
            manifest = run / 'run.json'
            state = dict(corpus=str(corpus), profiles=str(auth))
            manifest.write_text(json.dumps(state))
            with self.assertRaises(ValueError):
                clean(run)
            self.assertTrue(corpus.exists())
            state['profiles'] = str(profiles)
            manifest.write_text(json.dumps(state))
            clean(run, dry_run=True)
            self.assertTrue(profiles.exists())
            self.assertTrue(corpus.exists())
            clean(run)
            clean(run)
            self.assertFalse(corpus.exists())
            self.assertFalse(profiles.exists())
            self.assertTrue(auth.is_dir())
            self.assertEqual(report.read_text(), 'evidence')
