"""Damage copies of one real portrait in memory. Never edit the input GLB."""
from contextlib import redirect_stdout
from io import StringIO
import json
from pathlib import Path
import sys

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
from check_lashes import Export, STATIONS, VERTICES, check


def run(path):
    model = Export(path, shared_meshes=['face'])
    assert check(path, blob=model.blob)
    hair, = (m for m in model.doc['meshes'] if m['name'] == 'hair')
    primitive, = hair['primitives']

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
            points = array(data, 'POSITION', '<f4')[-VERTICES:]
            change(points.reshape(-1, STATIONS, 2, 3))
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
        faces[-1] = faces[-2]

    def detach(data):
        array(data, 'JOINTS_0', 'u1')[-1, 0] = 0

    geometry('detached', move((22, 0), [0., 0., 0.001]))
    geometry('buried', move((-5, -1), [0., 0., -0.012]))
    geometry('crossings', move((145, 3), [0., 0., -0.01]))
    geometry('wrong_margin', move((-26, 0), [0., 0.003, 0.]))
    geometry('reversed', reverse)
    geometry('unordered', reorder)
    reject('indices', disconnect)
    reject('binding', detach)


if __name__ == '__main__':
    if not __debug__:
        raise RuntimeError('enable assertions for GLB checks')
    file, = sys.argv[sys.argv.index('--') + 1:]
    run(Path(file))
