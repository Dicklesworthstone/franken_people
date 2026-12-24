"""Damage copies of an actual five-pose portrait series in memory."""
from copy import deepcopy
import json
from pathlib import Path
import sys

import numpy as np

from check_motion_surface import Export
from check_profile import clearance, landmarks, measure, meridian, silhouettes, study


def reject(label, reason, check, *args):
    try:
        check(*args)
    except AssertionError as error:
        assert reason in str(error), error
        print(json.dumps(dict(damage=label, rejected=True)))
        return
    raise AssertionError("accepted " + label)


def check(paths):
    samples = sorted((measure(p) for p in paths), key=lambda e: e[0]["jaw_rad"])
    study(samples)
    reject("missing step", "incomplete jaw sweep", study, samples[:-1])
    reject("duplicate step", "wrong jaw angle", study, samples[:4]+samples[3:4])
    bad = deepcopy(samples)
    bad[1][0]["subject"] += "-different"
    reject("different subject", "mixed portrait inputs", study, bad)
    bad = deepcopy(samples)
    bad[2][2][0] += .001
    reject("drifting pivot", "moving hinge", study, bad)
    for name in samples[0][1]:
        bad = deepcopy(samples)
        bad[-1][1][name][0, 1] += .001
        reject("detached " + name, "crown left its arch", study, bad)

    report, teeth, _ = samples[0]
    assert len(teeth) == 16 and len(report["crown_gaps"]) == 14
    path, = [p for p in paths if p.name == report["file"]]
    model = Export(path, shared_meshes=("face", "pinna_L", "pinna_R"))
    world = model.transforms(0, 0.)
    center = world[105:107, :3, 3].mean(axis=0)
    face = (model.skin(0, 0.)[0] - center) @ world[103, :3, :3]
    a, b = "upper_1_R", "upper_1_L"
    edge = min(teeth[k][:, 1].min() for k in (a, b))
    first, second = [(teeth[k], Export(path, shared_meshes=[k], blob=model.blob).faces)
                     for k in (a, b)]
    original = report["crown_gaps"][a+" "+b]
    assert original["rows"] > 0 and original["step_m"] <= .00005
    for change in (-.001, .001):
        dx = change - original["closest_m"]
        gap = clearance(first, (second[0]+[dx, 0., 0.], second[1]))
        assert abs(gap["closest_m"] - change) < 1.e-10
        assert (gap["longest_span_m"] > 0.) == (change < 0)
    reject("disjoint crowns", "no shared crown height", clearance, first,
           (second[0]+[0., .1, 0.], second[1]))
    unit = report["eye_spacing_m"] / 64.2
    levels = np.arange(edge-12*unit, 64*unit, 2*unit)
    collapsed = face.copy()
    collapsed[:, 0] = 0.
    reject("collapsed frontal width", "empty silhouette", silhouettes,
           collapsed, model.faces, levels)
    heights = np.arange(edge-16*unit, 0., unit/8)
    for side in [-5., 5.]:
        front = meridian(face, model.faces, side*unit, heights)
        landmarks(heights, front, edge, unit)
        flat = front.copy()
        flat[heights < edge+18*unit] = front.min()
        reject(f"fused rolls {side}", "no distinct lip rolls", landmarks,
               heights, flat, edge, unit)
        reversed_tip = front.copy()
        reversed_tip[0] = front.max() + unit
        reject(f"lowered peak {side}", "nasal peak", landmarks,
               heights, reversed_tip, edge, unit)


if __name__ == "__main__":
    if not __debug__:
        raise RuntimeError("enable assertions for profile checks")
    check(list(map(Path, sys.argv[1:])))
