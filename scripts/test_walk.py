"""Controls for walk clearance, including a planted 10 mm intrusion on each hand.

python3 -B scripts/test_walk.py [walk.glb ...]
"""
import argparse
from copy import copy, deepcopy
from hashlib import sha256
import json
from pathlib import Path
from types import SimpleNamespace

import numpy as np

from check_swing import dot, nearest
from check_walk import Chart, Export, Patch, SIDES, landmarks, measure, seam_contacts, separation, signed, surface, swept, validate


def mesh(points, faces):
    return SimpleNamespace(points_mm=points*1000., faces=np.asarray(faces))


def wall(chart, indices):
    patch = Patch(chart, np.asarray(indices))
    return patch, patch.bounds(.001*chart.points_mm)


def planes():
    # The diagonal is shared. Test the sign on both sides and a point
    # whose closest spot falls outside the projection of the square.
    p = np.array([[0., 0., 0.], [1., 0., 0.], [1., 1., 0.], [0., 1., 0.],
                  [.3, .2, -.1], [.7, .2, .1], [.7, .5, .1]])
    chart = mesh(p, [[0, 1, 2], [0, 2, 3], [4, 5, 6], [0, 1, 3]])
    plate = wall(chart, [0, 1])
    edge = wall(chart, [2])
    sites = np.array([[.6, .2, .01], [.5, .5, -.01], [.5, .5, 0.], [-.03, .4, .04]])
    np.testing.assert_allclose(signed(sites, p, plate), [.01, -.01, 0., .05], atol=1e-14, rtol=0.)
    # No point of the test triangle lies in the plane. Its edges pierce it.
    assert separation(p, edge, plate)["distance_m"] == 0.
    assert seam_contacts(p, plate, edge[0]) == [[0, 2]]
    assert not seam_contacts(p, plate, wall(chart, [3])[0])


def exhaustive():
    # Include uneven and non-power-of-two patches and a single face.
    rng = np.random.default_rng(12)
    for n, m in ((1, 1), (1, 7), (5, 29), (23, 7), (66, 19)):
        faces = np.arange(3*(n+m)).reshape(-1, 3)
        p = rng.normal(size=(faces.size, 3))
        p[3*n:, 0] += 5.
        chart = mesh(p, faces)
        i, j = np.indices((n, m)).reshape(2, -1)
        a, b = nearest(p[faces[i]], p[faces[n+j]])
        exact = np.sqrt(dot(a-b, a-b).min())
        first, second = wall(chart, np.arange(n)), wall(chart, n+np.arange(m))
        for one, two in ((first, second), (second, first)):
            got = separation(p, one, two)["distance_m"]
            assert abs(got-exact) < 1e-12, (n, m, got, exact)


def incomplete(full, chart):
    validate(full, chart)
    wrist, = [k for k in full.joints if full.nodes[k]["name"] == "wrist.L"]
    for defect in ("wrist", "time", "quaternion"):
        clip = copy(full)
        clip.channels = full.channels.copy()
        key = (wrist, "rotation")
        if defect == "wrist":
            del clip.channels[key]
        elif defect == "time":
            clip.times = full.times[:-1]
        else:
            clip.channels[key] = full.channels[key].copy()
            clip.channels[key][0] = 0.
        try:
            validate(clip, chart)
        except AssertionError as error:
            assert str(error), defect
        else:
            raise AssertionError(f"missed {defect}")


def plant(full, chart, groups):
    # Restrict the test to two original keys. Move each wrist in its
    # parent's frame for the second one only. All skinning and the thumb
    # pose relative to the wrist still come from the exported animation.
    clip = copy(full)
    clip.times = full.times[:2]
    clip.doc = deepcopy(full.doc)
    clip.doc["asset"]["extras"]["playback"].update(samples=2, duration_s=clip.times[-1])
    clip.channels = {name: data[:2].copy() for name, data in full.channels.items()}
    clean = measure(clip, chart, groups)
    assert clean["passed"], clean["minimum_m"]
    world = clip.transforms(1, 0.)
    p, _ = clip.skin(1, 0.)
    for side, sign in SIDES:
        suffix = ".L" if sign == 1 else ".R"
        wrist, = [i for i in clip.joints if clip.nodes[i]["name"] == "wrist"+suffix]
        target = np.array([174.*sign, 0., 690.])
        # Choose a real face of the outer thigh using the authored chart.
        ids = groups[0][side+"_leg"].triangles
        offsets = chart.points_mm[ids].mean(axis=1)-target
        a, b, c = p[ids[dot(offsets, offsets).argmin()]]
        outward = np.cross(b-a, c-a)
        outward /= np.linalg.norm(outward)
        assert sign*outward[0] > .5
        inside = (a+b+c)/3-.010*outward
        tip = landmarks(clip, chart, sign)["thumb"]
        local = world[clip.parents[wrist], :3, :3].T@(inside-p[tip])
        rest = np.asarray(clip.nodes[wrist].get("translation", [0., 0., 0.]))
        channel = clip.channels.setdefault((wrist, "translation"), np.tile(rest, (2, 1)))
        channel[1] += local
    changed = measure(clip, chart, groups)
    # The interval bound assumes fixed local offsets. It must refuse
    # the moving wrist offset, even if the two key samples were clear.
    try:
        swept(clip, chart, groups)
    except ValueError as error:
        assert "moving local offset" in str(error)
    else:
        raise AssertionError("accepted moving wrist offsets")
    # Give the same wrist displacement to both poses. The invalid second
    # pose stays exactly as before and now follows a supported trajectory.
    fixed = copy(clip)
    fixed.nodes = deepcopy(clip.nodes)
    fixed.channels = clip.channels.copy()
    for i, action in clip.channels:
        if action == "translation" and i != 0:
            fixed.nodes[i][action] = fixed.channels.pop((i, action))[1].tolist()
    np.testing.assert_array_equal(fixed.skin(1, 0.)[0], clip.skin(1, 0.)[0])
    bounds = swept(fixed, chart, groups)
    assert not bounds["passed"]
    assert bounds["intervals"]["thighs"]["lower_m"] > 0.
    assert not changed["passed"]
    assert changed["keys"][0] == clean["keys"][0]
    signed_mm = {}
    for side, _ in SIDES:
        hit = changed["keys"][1][side]
        sweep = bounds["intervals"][side]
        assert sweep["lower_m"] == 0. and sweep["upper_m"] < 1e-10
        signed_mm[side] = 1000.*hit["sites_m"]["thumb"]
        # A neighbouring triangle may be slightly closer on a curved thigh.
        assert abs(signed_mm[side]+10.) < .1, hit
        assert hit["distance_m"] < 1e-10, hit
    return dict(source_sha256=sha256(full.blob).hexdigest(), key=1, planted_m=.010,
                signed_mm=signed_mm, detected=not changed["passed"])


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("files", nargs="*", type=Path)
    parser.add_argument("--solid", type=Path, default=Path(__file__).resolve().parents[1]/"assets/body.fpsolid")
    args = parser.parse_args()
    if not __debug__:
        parser.error("run with Python assertions enabled")
    planes()
    exhaustive()
    print("Signs, seam contacts and exhaustive triangle pairs passed")
    if args.files:
        chart = Chart(args.solid)
        groups = surface(chart)
        for path in args.files:
            model = Export(path)
            incomplete(model, chart)
            print(json.dumps(plant(model, chart, groups), allow_nan=False))
