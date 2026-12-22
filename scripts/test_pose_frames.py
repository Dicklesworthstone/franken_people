"""Mutation checks using actual synthetic exports from check_pose_frames.py."""
import argparse
from copy import deepcopy
import json
from pathlib import Path

import numpy as np

from check_pose_frames import bind_error, checked_model, read_reports, verify_frame


def main(fits, exports):
    example = json.loads((fits / 'adult.json').read_bytes())
    fit, subject = example['fit'], example['person']['id']
    native = read_reports(fits / 'events.jsonl')[subject, 'reach', 'joints']

    def load(preset):
        key = 'adult-' + preset
        model = checked_model(exports / (key + '.glb'), fit, subject)
        return model, json.loads((exports / (key + '.json')).read_bytes())

    original, bind = load('fitted_bind')
    model, wasm = load('reach')
    landmarks = bind['landmarks']
    rest, _ = bind_error(original, landmarks)

    def check(a=native, b=wasm):
        return verify_frame(model, a, b, rest, landmarks)

    check()
    equivalent = deepcopy(wasm)
    for joint in equivalent['landmarks']:
        for key in ('local_xyzw', 'world_xyzw'):
            joint[key] = [-v for v in joint[key]]
    check(b=equivalent)

    def reject(case, operation):
        try:
            operation()
        except (AssertionError, KeyError):
            print(json.dumps(dict(case=case, rejected=True)))
            return
        raise AssertionError('accepted ' + case)

    standing, joints = load('stand')
    reject('stand used as fitted bind', lambda: bind_error(standing, joints['landmarks']))
    wrong = deepcopy(landmarks)
    wrong[2]['local_translation_m'][1] += 0.003
    reject('bind local offset', lambda: bind_error(original, wrong))
    wrong = deepcopy(landmarks)
    wrong[-1]['name'] = wrong[3]['name']
    reject('duplicate name', lambda: bind_error(original, wrong))
    original.binds = original.binds.copy()
    original.binds[1, 2, 3] -= 0.0005
    reject('inverse bind displacement', lambda: bind_error(original, landmarks))

    for key, value in [('frame', 'rest'), ('axes', 'Y up'), ('units', 'mm'),
                       ('id', 'unrelated'), ('basis_sha256', ''), ('qualification', '')]:
        reject(key, lambda: check(a={**native, key: value}))
    reject('missing tip', lambda: check(b={**wasm, 'landmarks': wasm['landmarks'][:-1]}))
    for key, value in [('index', 0), ('name', 'wrong'), ('parent', None), ('side', 'other'),
                       ('head_m', [0.]), ('local_translation_m', [0., 0., np.nan]),
                       ('local_xyzw', [0., 0., 0., 0.]), ('world_xyzw', [1., 0., 0., 0.])]:
        damaged = deepcopy(wasm)
        damaged['landmarks'][3][key] = value
        reject(key, lambda: check(b=damaged))
    # Agreement between the two APIs alone cannot catch these shared errors.
    for key in ('head_m', 'tail_m', 'local_translation_m'):
        a, b = deepcopy(native), deepcopy(wasm)
        for report in (a, b):
            report['landmarks'][3][key][0] += 0.0005
        reject('both reports ' + key, lambda: check(a, b))


if __name__ == '__main__':
    if not __debug__:
        raise RuntimeError('enable assertions for frame checks')
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('fits', type=Path)
    parser.add_argument('exports', type=Path)
    args = parser.parse_args()
    main(args.fits, args.exports)
