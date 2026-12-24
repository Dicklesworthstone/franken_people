"""Check the clean-build recipe list without running a compiler."""
import ast
import unittest

if __package__:
    from .rebuild import RECIPES, ROOT, TARGETS
else:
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


if __name__ == '__main__':
    unittest.main()
