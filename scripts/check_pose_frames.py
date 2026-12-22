"""Compare CLI joints, Wasm joints and the skinned GLBs from the two form studies.

Usage: python3 scripts/check_pose_frames.py out/fits out/exports
Print one JSON record per synthetic subject and pose. Body coordinates are
X left, Y posterior and Z up. Rig stations do not imply anatomical accuracy.
"""
import argparse
from hashlib import sha256
import json
from pathlib import Path
import sys

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
from check_motion_surface import Export, rotation
from check_forms import PROFILES


POSES = ('stand', 'seated', 'reach')
# A GLB stores inverse binds and rest positions as float32. The joint nodes
# and the two landmark reports retain double-precision JSON numbers.
FLOAT = 1e-6
DOUBLE = 1e-10
AXES = 'X left, Y posterior, Z up'
TO_BODY = np.array([[1., 0., 0.], [0., 0., -1.], [0., 1., 0.]])


def read_reports(path):
    records = {}
    for line in path.read_text().splitlines():
        event = json.loads(line)
        argv = event['argv']
        if argv[0] not in ('pose', 'joints'):
            continue
        assert event['exit'] == 0 and not event['stderr']
        reply = json.loads(event['stdout'])
        assert reply['ok'] and reply['command'] == argv[0] and not reply['dry_run']
        data = reply['data']
        subject = data['id'] if argv[0] == 'joints' else data['person']['id']
        key = (subject, argv[argv.index('--preset') + 1], argv[0])
        assert key not in records
        records[key] = data
    return records


def checked_model(path, fit, subject):
    model = Export(path)
    extra = model.doc['asset']['extras']
    assert (extra['id'], extra['model'], extra['shapeBasis']) == (
        subject, fit['model'], fit['basis_sha256'])
    assert not model.channels and len(model.joints) == fit['joints']
    assert len(model.vertices) == fit['vertices'] and len(model.faces) == fit['triangles']
    return model


def norm_max(v):
    return float(np.linalg.norm(v, axis=-1).max())


def vector(v, size=3):
    p = np.asarray(v)
    assert p.shape == (size,) and np.isfinite(p).all()
    return p


def quat(q):
    assert abs(np.linalg.norm(vector(q, 4)) - 1.) < DOUBLE
    return rotation(q)


def bind_error(model, landmarks):
    """Use fitted_bind. The create export, a-pose and zero pose all move the arms."""
    assert not model.targets
    assert len({node['name'] for node in model.nodes[:len(model.joints)]}) == len(model.joints)
    matrices = model.transforms(0, 0.)
    assert np.max(abs(matrices[:, :3, :3] - np.eye(3))) < DOUBLE
    residual = float(np.max(abs(matrices @ model.binds - np.eye(4))))
    points, heads = model.skin(0, 0.)
    shift = norm_max(points - model.vertices)
    assert residual < FLOAT and shift < FLOAT
    rest = heads @ TO_BODY.T
    assert len(landmarks) == len(rest)
    for i, joint in enumerate(landmarks):
        assert (joint['index'], joint['name'], joint['parent']) == (i, model.nodes[i]['name'], model.parents[i])
        assert norm_max(vector(joint['head_m']) - rest[i]) < DOUBLE
        local = TO_BODY @ vector(model.nodes[i]['translation'])
        assert norm_max(vector(joint['local_translation_m']) - local) < DOUBLE
        for q in (joint['world_xyzw'], joint['local_xyzw'], model.nodes[i]['rotation']):
            assert np.max(abs(quat(q) - np.eye(3))) < DOUBLE
    return rest, dict(identity_max=residual, bind_vertex_max_m=shift,
                      bind_ground_m=float(points[:, 1].min()))


def verify_frame(model, native, wasm, rest, bind):
    assert native['axes'] == AXES and native['frame'] == 'posed'
    assert native['units'] == wasm['units'] == 'm'
    extra = model.doc['asset']['extras']
    assert (native['id'], native['model'], native['basis_sha256']) == (
        extra['id'], extra['model'], extra['shapeBasis'])
    assert len(rest) == len(native['landmarks']) == len(wasm['landmarks']) == len(model.joints)
    world = model.transforms(0, 0.)
    vertices, heads = model.skin(0, 0.)
    heads = heads @ TO_BODY.T
    delta = heads - rest
    discrepancy = []
    length_drift = []
    for i, (a, b) in enumerate(zip(native['landmarks'], wasm['landmarks'], strict=True)):
        node = model.nodes[i]
        parent = model.parents[i]
        assert a['index'] == b['index'] == i
        assert a['name'] == b['name'] == node['name']
        assert a['parent'] == b['parent'] == parent
        assert a['side'] == b['side'] == bind[i]['side']
        assert (node['name'], parent) == (bind[i]['name'], bind[i]['parent'])
        if parent is not None:
            now = np.linalg.norm(heads[i] - heads[parent])
            before = np.linalg.norm(rest[i] - rest[parent])
            length_drift.append(abs(now - before))
        for key in ('head_m', 'tail_m', 'local_translation_m'):
            discrepancy.append(float(np.linalg.norm(vector(a[key]) - vector(b[key]))))
        discrepancy.append(float(np.linalg.norm(heads[i] - a['head_m'])))
        local = TO_BODY @ node['translation']
        discrepancy.append(float(np.linalg.norm(local - a['local_translation_m'])))
        bone = vector(bind[i]['tail_m']) - rest[i]
        tail = heads[i] + TO_BODY @ world[i, :3, :3] @ TO_BODY.T @ bone
        discrepancy.append(float(np.linalg.norm(tail - a['tail_m'])))
        for key, q in (('local_xyzw', quat(node['rotation'])), ('world_xyzw', world[i, :3, :3])):
            for joint in (a, b):
                assert np.max(abs(TO_BODY @ q @ TO_BODY.T - quat(joint[key]))) < DOUBLE
    assert np.isfinite(delta).all() and np.isfinite(discrepancy).all()
    assert max(discrepancy) < DOUBLE and max(length_drift) < DOUBLE
    assert norm_max(delta) > DOUBLE and native['qualification']
    assert np.isfinite(vertices).all()
    return dict(units='m', axes=AXES, qualification=native['qualification'],
                pose=native['pose'], joint_count=len(delta),
                head_delta_m={model.nodes[i]['name']: v.tolist() for i, v in enumerate(delta)},
                max_joint_displacement_m=norm_max(delta), max_landmark_difference_m=max(discrepancy),
                max_length_drift_m=float(max(length_drift)),
                glb_height_range_m=[float(vertices[:, 1].min()), float(vertices[:, 1].max())])


def surface(fits, exports, stem, model, native, result):
    """OBJ retains all influences. The GLB may have four per vertex."""
    file = stem + '.obj'
    artifact = result['artifact']
    assert artifact['path'] == file and artifact['published']
    assert result['pose'] == native['pose']
    assert result['fit']['basis_sha256'] == native['basis_sha256']

    def read(folder):
        data = (folder / file).read_bytes()
        lines = data.splitlines()
        assert lines[0].decode() == '# FrankenPeople ' + native['id']
        v = np.array([x.split()[1:] for x in lines if x.startswith(b'v ')], dtype=float)
        assert v.shape == model.vertices.shape and np.isfinite(v).all()
        faces = [x for x in lines if x.startswith(b'f ')]
        assert len(faces) == len(model.faces)
        return sha256(data).hexdigest(), v, faces

    digest, points, faces = read(fits)
    assert digest == artifact['sha256']
    wasm_digest, other, triangles = read(exports)
    assert faces == triangles
    # OBJ prints eight decimal places. Two roundings can differ by one
    # last place per component, including across native and Wasm targets.
    delta = norm_max(points - other)
    assert delta <= np.sqrt(3.) * 1e-8 + 1e-14
    lo, hi = float(points[:, 2].min()), float(points[:, 2].max())
    assert abs(result['ground_penetration_m'] - max(0., -lo)) < 1e-8
    return dict(native_obj_sha256=digest, wasm_obj_sha256=wasm_digest, obj_max_delta_m=delta,
                obj_height_range_m=[lo, hi], foot_drift_m=result['foot_drift_m'],
                ground_penetration_m=result['ground_penetration_m'])


def main(fits, exports):
    records = read_reports(fits / 'events.jsonl')
    for name in PROFILES:
        result = json.loads((fits / (name + '.json')).read_bytes())
        fit, subject = result['fit'], result['person']['id']
        prefix = name + '-fitted_bind'
        original = checked_model(exports / (prefix + '.glb'), fit, subject)
        digest = sha256(original.blob).hexdigest()
        bind = json.loads((exports / (prefix + '.json')).read_bytes())
        assert bind['units'] == 'm'
        landmarks = bind['landmarks']
        rest, identity = bind_error(original, landmarks)
        for pose in POSES:
            stem = name + '-' + pose
            model = checked_model(exports / (stem + '.glb'), fit, subject)
            assert np.array_equal(original.binds, model.binds)
            assert np.array_equal(original.vertices, model.vertices)
            assert np.array_equal(original.faces, model.faces)
            native = records[subject, pose, 'joints']
            check = surface(fits, exports, stem, model, native, records[subject, pose, 'pose'])
            wasm = json.loads((exports / (stem + '.json')).read_bytes())
            report = verify_frame(model, native, wasm, rest, landmarks)
            print(json.dumps(dict(example=name, preset=pose, id=subject, model=fit['model'],
                                  basis_sha256=fit['basis_sha256'], bind_sha256=digest,
                                  posed_sha256=sha256(model.blob).hexdigest(), **identity, **report, **check),
                             allow_nan=False), flush=True)


if __name__ == '__main__':
    if not __debug__:
        raise RuntimeError('enable assertions for frame checks')
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('fits', type=Path)
    parser.add_argument('exports', type=Path)
    args = parser.parse_args()
    main(args.fits, args.exports)
