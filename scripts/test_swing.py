"""Analytic hand-pass checks using the actual GLB sampler.

python3 scripts/test_swing.py [walk.glb ...]
"""
import argparse
from copy import copy
from hashlib import sha256
import json
import math
from pathlib import Path

import numpy as np

from check_motion_surface import Export
from check_swing import SEARCH_M, body_point, bound, nearest, subset, undecided
from film_swing import film_event, visible, window
from sole_bounds import curvature


def camera_cases():
    times = window(0., 2., [.1, .1167], .102)
    assert len(times) == 15 and times[6] == .102
    assert times[0] < .1 and times[-1] > .1167
    short = window(0., 2., [.020, .022], .021)
    assert short[0] == 0 and not any(.020 <= t <= .022 for t in short)
    assert window(0., 2., [0., .01], .006) is None
    assert window(0., 2., [1.99, 2.], 1.995) is None
    for count, status in ((0, "outside search"), (1, "unresolved")):
        side = dict(closest_sample=None, lower_m=.005, counts=dict(unresolved=count))
        assert film_event(None, None, None, None, "left", side, 1.)["status"] == status
    points = np.array([[-1., -1., .5], [1., -1., .5], [0., 1., .5]])
    faces = np.array([[0, 1, 2]])
    eye = np.array([0., 0., 1.])
    assert not visible(points, faces, eye, np.zeros(3))
    assert visible(points, faces, eye, np.array([0., 0., .5]))
    assert visible(points, faces, eye, np.array([3., 0., 0.]))


def triangles():
    # Consider touching, disjoint, coplanar, nested and piercing triangles.
    triangle = [[0., 0., 0.], [2., 0., 0.], [0., 2., 0.]]
    cases = [
        (triangle, 0.),
        ([[3, 0, 0], [4, 0, 0], [3, 2, 0]], 1.),
        ([[3, 0, 1], [4, 0, 1], [3, 2, 1]], math.sqrt(2)),
        ([[.5, .5, 2], [.75, .5, 2], [.5, .75, 2]], 2.),
        ([[.5, .5, -1], [.5, .5, 2], [.5, 1, 2]], 0.),
        ([[.4, 1.9, .5], [1.9, .4, .5], [2, 2, .5]], math.sqrt(.295)),
    ]
    a = np.array([triangle]*len(cases) + [[[-1, 0, 0], [1, 0, 0], [-1, 0, -1]]])
    b = np.array([t for t, _ in cases] + [[[0, -1, .25], [0, 1, .25], [0, 1, 1]]])
    expected = np.array([d for _, d in cases]+[.25])
    for x, y in ((a, b), (b, a), (a[:, ::-1], b[:, ::-1])):
        for scale in (.01, 1., 10.):
            p, q = nearest(x*scale+1., y*scale+1.)
            assert np.max(abs(np.linalg.norm(p-q, axis=1)-expected*scale)) < 1e-12
    # The final connector touches two skew edges away from their vertices.
    p, q = nearest(a, b)
    assert np.array_equal(p[-1], [0., 0., 0.]) and np.array_equal(q[-1], [0., 0., .25])
    assert body_point([1., 2., 3.]) == [1., -3., 2.]
    # A degenerate midpoint chord must trigger evaluation of the real arc.
    assert list(undecided((a[:1], -a[:1]), (a[:1], a[:1]), 0.)) == [0]


def example(height):
    """Two tiny patches. The top one turns past the bottom at fraction 1/4."""
    model = Export.__new__(Export)
    model.joints, model.parents, model.nodes = [0, 1], [None, 0], [{}, {}]
    model.times = np.array([0., 1.])
    model.targets, model.strengths, model.default = [], [], np.array([])
    model.binds = np.stack((np.eye(4), np.eye(4)))
    face = np.array([[.1, 0., 0.], [.101, 0., 0.], [.1, .001, 0.]])
    model.vertices = np.concatenate((face+[0., 0., height], face))
    # Only the innermost corner attains the minimum height. Its circle
    # touches the stationary triangle at a single point at zero angle.
    model.vertices[1:3, 2] += .001
    model.faces = np.arange(6).reshape(2, 3)
    model.indices = np.repeat([1, 0], 3)[:, None]
    model.weights = np.ones((6, 1))
    keys = [[0., 0., math.sin(r/2), math.cos(r/2)] for r in (-.5, 1.5)]
    model.channels = {(1, "rotation"):np.array(keys)}
    return model


def chords(model, times):
    limits = curvature(model, morphs=True)
    start, _ = model.skin(0, 0.)
    for key, limit in enumerate(limits):
        end, _ = model.skin(key+1, 0.)
        for t in times:
            p, _ = model.skin(key, t)
            err = np.linalg.norm(p-((1.-t)*start+t*end), axis=1).max()
            assert err <= .5*limit*t*(1.-t)+1e-12, (key, t, err, limit)
        start = end
    return len(limits)*len(times)


def check_sample(model, sample):
    """Independently locate both reported points on the actual moving faces."""
    k, t = sample["key"], sample["fraction"]
    assert 0 <= k < len(model.times)-1 and 0. <= t <= 1.
    assert abs(model.times[k]*(1.-t)+model.times[k+1]*t-sample["time_s"]) < 1e-12
    faces = sample["faces"]
    assert len(set(faces)) == 2 and 0 <= min(faces) < max(faces) < len(model.faces)
    mesh = subset(model, model.faces[faces].ravel())
    vertices, _ = mesh.skin(k+1, 0.) if t == 1. else mesh.skin(k, t)
    points = sample["hand_m"], sample["leg_or_trunk_m"]
    assert abs(math.dist(*points)-sample["distance_m"]) < 1e-12
    for triangle, (x, y, z) in zip(vertices.reshape(2, 3, 3), points, strict=True):
        system = np.vstack((triangle.T, np.ones(3)))
        target = [x, z, -y, 1.]
        barycentric, _, rank, _ = np.linalg.lstsq(system, target, rcond=None)
        assert rank == 3 and barycentric.min() >= -1e-9, "outside triangle"
        assert np.linalg.norm(system@barycentric-target) < 1e-11, "off surface"


def between_keys():
    ids = np.array([0]), np.array([1])
    for height in (0., .0017, .006):
        model = example(height)
        for t in (0., .5, 1.):
            xyz, _ = model.skin(0, t)
            p, q = nearest(xyz[None, :3], xyz[None, 3:])
            assert np.linalg.norm(p-q) > SEARCH_M
        incomplete = bound(model, ids, max_depth=0)
        assert incomplete["counts"]["unresolved"] and incomplete["lower_m"] == 0.
        result = bound(model, ids)
        assert result["counts"]["unresolved"] == 0
        if height > SEARCH_M:
            assert result["lower_m"] == SEARCH_M and result["upper_m"] is None
            assert result["closest_sample"] is None
        else:
            assert result["lower_m"] <= height and abs(result["upper_m"]-height) < 1e-12
            sample = result["closest_sample"]
            assert sample["time_s"] == .25 and sample["faces"] == [0, 1]
            check_sample(model, sample)
            shifted = dict(sample)
            for field in ("hand_m", "leg_or_trunk_m"):
                shifted[field] = np.add(sample[field], [.01, 0., 0.])
            try:
                check_sample(model, shifted)
            except AssertionError as error:
                assert str(error) in ("outside triangle", "off surface")
            else:
                raise AssertionError("accepted a displaced pair with the original distance")

    # The same closest approach, this time from a linear morph alone.
    model = example(.002)
    model.vertices[:3, 1] -= .02
    offset = np.zeros_like(model.vertices)
    offset[:3, 1] = .08
    model.targets, model.default = [offset], np.zeros(1)
    model.strengths = [(2, np.zeros(1))]
    model.channels = {(2, "weights"):np.array([[0.], [1.]])}
    result = bound(model, ids)
    assert result["lower_m"] > 0. and abs(result["upper_m"]-.002) < 1e-12
    model.channels.update(example(.002).channels)
    chords(model, np.arange(1, 32)/32)
    for new, reason in [({(2, "weights"):np.array([[0.], [np.nan]])}, "invalid morph"),
                        ({(3, "weights"):np.zeros((2, 1))}, "multiple morph")]:
        bad = copy(model)
        bad.channels = {**model.channels, **new}
        try:
            curvature(bad, morphs=True)
        except ValueError as error:
            assert reason in str(error)
        else:
            raise AssertionError("accepted "+reason)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("clips", nargs="*", type=Path)
    parser.add_argument("--report", type=Path, help="also verify closest samples in a saved JSONL run")
    args = parser.parse_args()
    if not __debug__:
        parser.error("run with Python assertions enabled")
    triangles()
    between_keys()
    camera_cases()
    print(json.dumps(dict(analytic_cases=True)), flush=True)
    rows = {}
    if args.report:
        with args.report.open() as stream:
            for number, line in enumerate(stream, 1):
                try:
                    row = json.loads(line)
                except json.JSONDecodeError as error:
                    parser.error(f"{args.report} line {number} contains invalid JSON ({error.msg})")
                assert "error" not in row and row["sha256"] not in rows
                rows[row["sha256"]] = row
        assert rows, "empty report"
    for path in args.clips:
        full = Export(path)
        verified = 0
        if args.report:
            row = rows.pop(sha256(full.blob).hexdigest())
            meta = full.doc["asset"]["extras"]
            assert (row["id"], row["model"], row["basis_sha256"]) == (meta["id"], meta["model"], meta["shapeBasis"])
            assert set(row["sides"]) == {"left", "right"}
            for side in row["sides"].values():
                assert side["counts"]["key_intervals"] == len(full.times)-1
                assert not side["counts"]["unresolved"]
                sample = side["closest_sample"]
                if sample:
                    assert side["lower_m"] <= side["upper_m"] == sample["distance_m"] <= SEARCH_M
                    check_sample(full, sample)
                    verified += 1
                else:
                    assert side["upper_m"] is None and side["lower_m"] == SEARCH_M
        # Include every target's most displaced vertex, as well as a uniform sample.
        peak = [np.argmax(np.linalg.norm(t, axis=1)) for t in full.targets]
        keep = np.unique(list(range(0, len(full.vertices), 128))+peak)
        count = chords(subset(full, keep), [.125, .25, .375, .5, .625, .75, .875])
        print(json.dumps(dict(file=path.name, vertices=len(keep), interior_samples=count,
                              verified_samples=verified)), flush=True)
    assert not rows, "unexpected clip in report"
