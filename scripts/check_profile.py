"""Measure four head silhouettes and both sides of a five-pose jaw study.

python3 scripts/check_profile.py out/joints/portrait-*.glb

Read the skinned triangles without textures. All distances are in metres
in the head frame centred between the eyes, with +Y up and +Z forward.
These are geometric features of a synthetic mesh, not clinical landmarks.
"""
from collections import defaultdict
from hashlib import sha256
import json
from pathlib import Path
import sys

import numpy as np

from check_motion_surface import Export

ANGLES = (0, 7, 15, 24, 32)


class MissingSection(AssertionError):
    """No intersection at these heights in one vertical slice of the head."""

    def __init__(self, axis, at, ys):
        self.axis = axis
        self.at = float(at)
        self.ys = ys.tolist()
        super().__init__(f"missing skin along vertical section {axis}={at:.9g} m "
                         f"at {len(ys)} heights from {ys.min():.9g} to {ys.max():.9g} m")


def meridian(points, faces, x, heights, *, axis="x"):
    """First hit of a frontal ray, including where the section turns back."""
    d = points[:, 0] - x
    side = d[faces] > 0
    tri = faces[side.any(axis=1) & ~side.all(axis=1)]
    i, j = tri.ravel(), np.roll(tri, -1, axis=1).ravel()
    hit = (d[i] > 0) != (d[j] > 0)
    i, j = i[hit], j[hit]
    t = d[i] / (d[i] - d[j])
    segments = (points[i] + t[:, None]*(points[j]-points[i])).reshape(len(tri), 2, 3)
    a, b = segments[:, 0, 1:], segments[:, 1, 1:]
    rows, k = np.where((a[None, :, 0] > heights[:, None]) !=
                       (b[None, :, 0] > heights[:, None]))
    front = np.full(len(heights), -np.inf)
    t = (heights[rows]-a[k, 0]) / (b[k, 0]-a[k, 0])
    np.maximum.at(front, rows, a[k, 1] + t*(b[k, 1]-a[k, 1]))
    missed = ~np.isfinite(front)
    if missed.any():
        raise MissingSection(axis, x, heights[missed])
    return front


def landmarks(heights, front, edge, unit):
    # Use the strongest recess between two rolls within 6 reference mm
    # of it. Exclude the upper part of the profile from the lip search.
    span = 48
    roll = np.lib.stride_tricks.sliding_window_view(front, span+1).max(axis=1)
    depth = np.minimum(roll[:-span], roll[span:]) - front[span:-span]
    window = (heights[span:-span] - edge) / unit
    k = np.argmax(np.where((window > -8) & (window < 11), depth, -np.inf)) + span
    lower = k - span + np.argmax(front[k-span:k])
    upper = k + 1 + np.argmax(front[k+1:k+span+1])
    tip = np.argmax(front)
    assert depth[k-span] > 0., "no distinct lip rolls"
    assert k-span < lower < k < upper < k+span, "roll outside search interval"
    assert upper < tip < len(front)-1, "nasal peak must lie above lips and below eyes"
    return {name: [float(heights[i]), float(front[i])] for name, i in
            zip(("lower", "fissure", "upper", "nasal"), (lower, k, upper, tip), strict=True)}


def sections(points, faces, levels):
    """Edge intersections indexed by horizontal cut.

    Each directed edge contributes its crossings with [lower, upper)
    levels. A closed oriented surface supplies each edge in both directions.
    """
    i, j = faces.ravel(), np.roll(faces, -1, axis=1).ravel()
    bounds = np.searchsorted(levels, points[:, 1])
    active = bounds[j] > bounds[i]
    lo = bounds[i[active]]
    count = bounds[j[active]] - lo
    # Flatten the ranges lo[i]..hi[i] for each edge into one list.
    rows = np.arange(count.sum()) + np.repeat(lo - (count.cumsum()-count), count)
    a, b = points[np.repeat(i[active], count)], points[np.repeat(j[active], count)]
    t = (levels[rows]-a[:, 1]) / (b[:, 1]-a[:, 1])
    return rows, a + t[:, None]*(b-a)


def bounds(rows, x, count):
    left, right = np.full(count, np.inf), np.full(count, -np.inf)
    np.minimum.at(left, rows, x)
    np.maximum.at(right, rows, x)
    assert np.isfinite(right-left).all() and np.all(right > left), "empty silhouette"
    return left, right


def silhouettes(points, faces, levels):
    """Horizontal extrema of triangle sections at orthographic azimuths."""
    rows, samples = sections(points, faces, levels)
    views = {}
    for azimuth in (-45, 0, 45, 90):
        angle = np.radians(azimuth)
        x = np.cos(angle)*samples[:, 0] + np.sin(angle)*samples[:, 2]
        left, right = bounds(rows, x, len(levels))
        slopes = np.arctan2(np.diff([left, right]), np.diff(levels))
        turns = np.abs(np.diff(slopes))
        assert np.all(turns.sum(axis=1) > 0.), "straight outline"
        views[str(azimuth)] = dict(max_width_m=float((right-left).max()),
                                   total_turn_rad=turns.sum(axis=1).tolist(),
                                   peak_turn_rad=turns.max(axis=1).tolist())
    return views


def clearance(first, second):
    """Frontal gap between two adjacent crown outlines over their common height."""
    a, b = (points[:, 1] for points, _ in (first, second))
    start, end = max(a.min(), b.min()), min(a.max(), b.max())
    assert end > start, "no shared crown height"
    count = int(np.ceil((end-start)/.00005))
    step = float((end-start)/count)
    levels = start + (np.arange(count)+.5)*step

    def outline(part):
        rows, xyz = sections(*part, levels)
        return bounds(rows, xyz[:, 0], count)

    gap = outline(second)[0] - outline(first)[1]
    # A narrow gap in a projection can still hide a physical gap in depth.
    # Use the same absolute width on every fit and record negative gaps too.
    width = .0001
    changes = np.diff(np.r_[0, gap <= width, 0])
    runs = np.flatnonzero(changes == -1) - np.flatnonzero(changes == 1)
    return dict(rows=count, step_m=step, closest_m=float(gap.min()), width_m=width,
                longest_span_m=int(runs.max(initial=0))*step)


def measure(path):
    model = Export(path, shared_meshes=("face", "pinna_L", "pinna_R"))
    assert len(model.times) == 1, "expected a static portrait"
    extras = model.doc["asset"]["extras"]
    world = model.transforms(0, 0.)
    joints = {model.nodes[i]["name"]: world[i] for i in model.joints}
    rotation = joints["head"][:3, :3]
    jaw = joints["jaw"]
    hinge = rotation.T @ jaw[:3, :3]
    angle = np.arctan2(hinge[2, 1], hinge[1, 1])
    eyes = np.stack([joints["eye."+side][:3, 3] for side in "LR"])
    origin = eyes.mean(axis=0)
    # Same reference spacing and sample interval as the portrait check.
    unit = np.linalg.norm(eyes[0]-eyes[1]) / 64.2
    assert .0003 < unit < .002, "invalid ocular spacing"

    def local(part):
        return (part.skin(0, 0.)[0] - origin) @ rotation

    teeth, gaps = {}, {}
    for arch in ("upper", "lower"):
        # +X is the subject's left. Walk across the arch from their right premolar.
        names = [f"{arch}_{i}_{side}" for side, i in
                 (("R", 4), ("R", 3), ("R", 2), ("R", 1),
                  ("L", 1), ("L", 2), ("L", 3), ("L", 4))]
        parts = []
        for name in names:
            part = Export(path, shared_meshes=[name], blob=model.blob)
            teeth[name] = local(part)
            parts.append((name, (teeth[name], part.faces)))
        if abs(angle) < 1.e-6:
            for (a, first), (b, second) in zip(parts[:-1], parts[1:], strict=True):
                gaps[a+" "+b] = clearance(first, second)
    edge = min(teeth["upper_1_"+side][:, 1].min() for side in "LR")
    face = local(model)
    levels = np.arange(edge-12*unit, 64*unit, 2*unit)
    report = dict(file=path.name, sha256=sha256(model.blob).hexdigest(), subject=extras["id"],
                  basis=extras["shapeBasis"],
                  model=extras["model"], portrait=extras["portrait"], jaw_rad=float(angle),
                  eye_spacing_m=float(unit*64.2), sections=len(levels),
                  views=silhouettes(face, model.faces, levels))
    if abs(angle) < 1.e-6:
        report["crown_gaps"] = gaps
        heights = np.arange(edge-16*unit, 0., unit/8)
        report["profile_yz_m"] = {}
        for side, offset in (("L", 5.), ("R", -5.)):
            front = meridian(face, model.faces, offset*unit, heights)
            report["profile_yz_m"][side] = landmarks(heights, front, edge, unit)
    return report, teeth, (jaw[:3, 3]-origin) @ rotation


def study(entries):
    """Track every vertex of all eight crowns in each arch."""
    assert len(entries) == len(ANGLES), "incomplete jaw sweep"
    rows = sorted(entries, key=lambda e: e[0]["jaw_rad"])
    base, neutral, pivot = rows[0]
    summaries = []
    for (source, teeth, point), expected in zip(rows, ANGLES, strict=True):
        report = dict(source)
        for key in ("subject", "model", "portrait", "basis"):
            assert report[key] == base[key], "mixed portrait inputs"
        angle = np.radians(expected)
        assert abs(report["jaw_rad"]-angle) < 1.e-6, "wrong jaw angle"
        assert np.linalg.norm(point-pivot) < 1.e-6, "moving hinge"
        c, s = np.cos(angle), np.sin(angle)
        bend = np.array([[1., 0., 0.], [0., c, -s], [0., s, c]])
        report["excursion_m"] = {}
        errors = []
        for name, start in neutral.items():
            assert len(start) and teeth[name].shape == start.shape
            lower = name.startswith("lower")
            target = (start-pivot) @ bend.T + pivot if lower else start
            error = np.linalg.norm(teeth[name]-target, axis=1).max()
            assert error < 1.e-6, ("crown left its arch", name, error)
            errors.append(error)
            if lower:
                distance = np.linalg.norm(teeth[name].mean(axis=0)-start.mean(axis=0))
                report["excursion_m"][name] = float(distance)
        report["max_arch_error_m"] = float(max(errors))
        summaries.append(report)
    return summaries


def main(paths):
    groups = defaultdict(list)
    for path in paths:
        item = measure(path)
        groups[item[0]["subject"]].append(item)
    assert groups, "provide one or more jaw studies"
    for entries in groups.values():
        for row in study(entries):
            print(json.dumps(row, allow_nan=False), flush=True)


if __name__ == "__main__":
    if not __debug__:
        raise RuntimeError("enable assertions for profile checks")
    main(map(Path, sys.argv[1:]))
