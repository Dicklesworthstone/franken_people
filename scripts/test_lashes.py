"""Damage copies of one real portrait in memory. Never edit the input GLB."""
from contextlib import redirect_stdout
from io import StringIO
import json
from pathlib import Path
import sys

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
import check_brows
import check_lashes
from check_motion_surface import Export


def run(path, *, brows=False):
    check = check_brows.check if brows else check_lashes.check
    model = Export(path, shared_meshes=['face'])
    assert check(path, blob=model.blob)
    primitive = check_lashes.facial_hair(model.doc['meshes'])

    # Preserve the real primitive while corrupting the enclosing draw list.
    def invalid(label, *draws):
        try:
            check_lashes.facial_hair(draws)
        except ValueError:
            print(json.dumps(dict(damage=label, rejected=True)), flush=True)
        else:
            raise AssertionError(label)

    if not brows:
        split = dict(name='brows', primitives=[primitive])
        combined = dict(name='hair', primitives=[primitive])
        empty = dict(primitive, extras=dict(primitive['extras'], brows=0))
        scalp = dict(name='hair', primitives=[dict(empty, mode=5)])
        assert check_lashes.facial_hair([scalp, split]) is primitive
        assert check_lashes.facial_hair([combined]) is primitive
        outside, = scalp['primitives']
        for order in ([outside, primitive], [primitive, outside]):
            assert check_lashes.facial_hair([dict(name='hair', primitives=order)]) is primitive
        invalid('duplicate draws', dict(name='hair', primitives=[primitive, primitive]))
        invalid('scalp alone', scalp)
        invalid('empty brow draw', dict(name='brows', primitives=[empty]))
        invalid('two carriers', split, combined)
        invalid('scalp strip as lashes', dict(name='hair', primitives=[dict(primitive, mode=5)]))

    if brows:
        n, stations, _, _ = check_brows.brows(model, primitive).shape
        stop = -check_lashes.VERTICES
        block = slice(stop - 2 * n * stations, stop)
    else:
        stations = check_lashes.STATIONS
        block = slice(-check_lashes.VERTICES, None)

    def array(data, attr, dtype):
        index = primitive['indices'] if attr == 'indices' else primitive['attributes'][attr]
        item = model.doc['accessors'][index]
        view = model.doc['bufferViews'][item['bufferView']]
        start = model.start + view.get('byteOffset', 0) + item.get('byteOffset', 0)
        width = {'VEC3': 3, 'VEC4': 4, 'SCALAR': 1}[item['type']]
        return np.frombuffer(data, dtype, count=item['count'] * width, offset=start).reshape(-1, width)

    def reject(label, damage):
        data = bytearray(model.blob)
        damage(data)
        assert data != model.blob
        output = StringIO()
        try:
            with redirect_stdout(output):
                ok = check(path, blob=data)
        except AssertionError:
            if label not in ('indices', 'binding'):
                raise
        else:
            result = json.loads(output.getvalue())
            assert not ok and any(row['failures'][label] for row in result['rows']), label
        print(json.dumps(dict(damage=label, rejected=True)), flush=True)

    def geometry(label, change):
        def damage(data):
            points = array(data, 'POSITION', '<f4')[block]
            change(points.reshape(-1, stations, 2, 3))
        reject(label, damage)

    def move(index, distance):
        def shift(strips):
            strips[index] += distance
        return shift

    def reverse(strips):
        strips[12, 2] = strips[12, 2, ::-1].copy()

    def reorder(strips):
        strips[[24, 26]] = strips[[26, 24]]

    def disconnect(data):
        faces = array(data, 'indices', '<u4')
        tip = -1 if not brows else -1 - 6 * (check_lashes.STATIONS - 1) * check_lashes.STRANDS
        faces[tip] = faces[tip - 1]

    def detach(data):
        array(data, 'JOINTS_0', 'u1')[block][-1, 0] = 0

    geometry('detached', move((22, 0), [0., 0., 0.001]))
    geometry('buried', move((-5, -1), [0., 0., -0.012]))
    geometry('crossings', move((145, 3), [0., 0., -0.01]))
    if brows:
        # Far enough to end below the eye from the highest brow.
        geometry('wrong_margin', move((-26, 0), [0., -0.03, 0.]))
    else:
        geometry('wrong_margin', move((-26, 0), [0., 0.003, 0.]))
    geometry('reversed', reverse)
    if not brows:
        geometry('unordered', reorder)
    reject('indices', disconnect)
    reject('binding', detach)


if __name__ == '__main__':
    if not __debug__:
        raise RuntimeError('enable assertions for GLB checks')
    args = sys.argv[sys.argv.index('--') + 1:]
    use_brows = args[:1] == ['--brows']
    file, = args[1:] if use_brows else args
    run(Path(file), brows=use_brows)
