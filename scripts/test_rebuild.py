"""Check recipe coverage and replay diagnostics without invoking Sculta."""
import ast
import json
from pathlib import Path
from tempfile import TemporaryDirectory
import unittest
from unittest.mock import patch

if __package__:
    from . import rebuild
    from .rebuild import RECIPES, ROOT, TARGETS
else:
    import rebuild
    from rebuild import RECIPES, ROOT, TARGETS


def missing_recipes(files):
    # Some drivers only import their ingredients inside design().
    required = set(TARGETS.values())
    for name in files:
        if not name.endswith('.py'):
            continue
        source = ROOT / 'tools' / name
        for node in ast.walk(ast.parse(source.read_bytes(), filename=str(source))):
            if isinstance(node, ast.Import):
                modules = [item.name for item in node.names]
            elif isinstance(node, ast.ImportFrom):
                module = ('sculpt.' if node.level else '') + (node.module or '')
                if module.rstrip('.') == 'sculpt':
                    modules = ['sculpt.' + item.name for item in node.names]
                else:
                    modules = [module]
            else:
                continue
            required.update(m.replace('.', '/') + '.py' for m in modules
                            if m.startswith('sculpt.'))
    return required.difference(files)


class RecipeList(unittest.TestCase):
    def test_every_import_is_in_the_clean_build(self):
        self.assertEqual(missing_recipes(RECIPES), set())

    def test_omitted_lazy_import(self):
        self.assertEqual(missing_recipes(set(RECIPES) - {'sculpt/skull.py'}),
                         {'sculpt/skull.py'})


class Replay(unittest.TestCase):
    """Feed tiny synthetic assemblies through the real replay loop."""

    def setUp(self):
        tmp = TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.root = Path(tmp.name).resolve()
        self.base = self.root / 'assets'
        self.base.mkdir()
        tools = self.root / 'tools'
        tools.mkdir()
        self.exe = self.root / 'compiler'
        self.exe.write_bytes(b'fixture')
        self.out = self.root / 'first'
        self.jobs, self.receipt = {}, {}
        self.program = b'program'
        self.obj = b'geometry'
        self.pack = b'pack'
        job = dict(source=rebuild.sha(self.program), obj=rebuild.sha(self.obj),
                   parts={'part': [4, 4, 1]})
        self.result = dict(jobs={'piece': job}, sha256=rebuild.sha(self.pack))
        for stem in TARGETS:
            self.reference(stem, self.result)
            (self.base / (stem + '.fpsolid')).write_bytes(self.pack)
            self.driver(stem)
        config = patch.multiple(rebuild, ROOT=self.root, RECIPES=list(TARGETS.values()))
        config.start()
        self.addCleanup(config.stop)

    def reference(self, stem, result):
        (self.base / (stem + '.json')).write_text(json.dumps(result))

    def driver(self, stem, **changes):
        files = {'piece.sculta': self.program, 'piece.obj': self.obj,
                 stem + '.fpsolid': self.pack, stem + '.json': json.dumps(self.result).encode()}
        files.update(changes)
        (self.root / 'tools' / TARGETS[stem]).write_text(
            'from pathlib import Path\nimport sys\nout = Path(sys.argv[1])\nout.mkdir()\n'
            f'for name, data in {files!r}.items():\n    (out / name).write_bytes(data)\n')

    def replay(self):
        rebuild.clean_build(self.out, self.exe, self.jobs, self.receipt)

    def test_exact_build_has_a_verification_receipt(self):
        self.replay()
        self.assertEqual(list(self.jobs), list(TARGETS))
        self.assertTrue(all('differences' not in job for job in self.jobs.values()))
        self.assertEqual((self.out / 'verification.json').read_bytes(),
                         json.dumps(self.receipt, indent=2, sort_keys=True).encode())
        self.assertEqual(len(self.receipt['outputs']), 6)

    def test_report_every_difference_and_finish_independent_builders(self):
        (self.base / 'body.fpsolid').write_bytes(b'old pack')
        old = dict(source=rebuild.sha(b'old source'), obj=rebuild.sha(b'old obj'),
                   parts={'part': [5, 6, 1]})
        self.reference('anatomy', dict(self.result, jobs={'piece': old}))
        self.reference('portrait', dict(self.result, extra='changed receipt only'))
        with self.assertRaises(ValueError) as raised:
            self.replay()
        self.assertIn('assets/body.fpsolid', str(raised.exception))
        self.assertIn('piece.sculta', str(raised.exception))
        self.assertIn('piece.obj', str(raised.exception))
        self.assertIn('assets/portrait.json', str(raised.exception))
        self.assertEqual(len(self.receipt['outputs']), 6)
        self.assertTrue(all(job['exit'] == 0 for job in self.jobs.values()))
        self.assertFalse((self.out / 'verification.json').exists())
        source, obj, receipt = self.jobs['anatomy']['differences']
        self.assertEqual(source['expected'], old['source'])
        self.assertEqual(obj['actual'], rebuild.sha(self.obj))
        self.assertEqual(receipt['part_counts'], {
            'piece': {'part': {'expected': [5, 6, 1], 'actual': [4, 4, 1]}}})

    def test_missing_and_added_jobs_have_explicit_sides(self):
        self.reference('body', dict(self.result, jobs={'former': self.result['jobs']['piece']}))
        with self.assertRaisesRegex(ValueError, 'former.obj'):
            self.replay()
        rows = {row['file']: row for row in self.jobs['body']['differences']}
        for ext in ('sculta', 'obj'):
            self.assertIsNone(rows['former.' + ext]['actual'])
            self.assertIsNone(rows['piece.' + ext]['expected'])

    def test_bad_receipt_identifies_the_file(self):
        for bad in (b'{', b'{"jobs": []}', b'{"jobs": {"piece": 1}}',
                    b'{"jobs": {"../piece": {"parts": {}, "source": "", "obj": ""}}}'):
            with self.subTest(receipt=bad):
                path = self.base / 'body.json'
                path.write_bytes(bad)
                with self.assertRaisesRegex(ValueError, 'body.json'):
                    rebuild.read_receipt(path)

    def test_inconsistent_builder_output_stops_the_pass(self):
        for filename in ('piece.sculta', 'piece.obj', 'body.fpsolid'):
            with self.subTest(filename=filename):
                self.out = self.root / filename
                self.driver('body', **{filename: b'corrupt'})
                with self.assertRaisesRegex(ValueError, filename):
                    self.replay()
                self.assertEqual(list(self.jobs), ['body'])
                self.assertFalse((self.out / 'verification.json').exists())


if __name__ == '__main__':
    unittest.main()
