"""Measure turning eyes and closing lids on the triangles of an exported portrait.

Export scripts/lid-motion.json at 8 Hz, then run this script on the GLBs.
Use --limits for scripts/gaze-limits.json. See docs/portrait.md. Distances
refer to a head scaled to 64.2 mm between eye joints, as in check_face.
"""
import argparse
import hashlib
import json
from pathlib import Path

import numpy as np

import check_face as face


FPS = 8
STEP = 0.1
# These are engineering limits for the surface, not measurements of vision.
# One ray around the visible edge allows for the rotating triangulation.
LIMITS = dict(turn_deg=0.1, rigid_mm=0.01, pivot_mm=0.01, outside_mm2=1.0,
              lost_mm2=2.0, corner_change_mm2=0.25, shut_mm=face.LIMITS["shut"])
JOINT = {"L": 105, "R": 106}


def schedule(keys, side, times):
    """Read commanded angles and lid strengths independently of the exported animation."""
    knots = [k["time_s"] for k in keys]
    poses = [k["pose"] for k in keys]
    expected = np.arange(round(knots[-1] * FPS) + 1) / FPS
    face.need(np.array_equal(times, expected), "wrong clock or missing gaze samples")

    def track(field, name):
        return np.interp(times, knots, [p.get(field, {}).get(name, 0.0) for p in poses])

    sign = 1 if side == "L" else -1
    yaw = track("angles_deg", "eyes") - sign * track("angles_deg", "converge")
    pitch = track("angles_deg", "eyes_up")
    prefix = "left." if side == "L" else "right."
    close = track("expression", prefix + "lid_close")
    tight = track("expression", prefix + "lid_tighten")
    return zip(np.radians(yaw), np.radians(pitch), close, tight, strict=True)


def intended(yaw, pitch):
    """Positive yaw looks towards anatomical left, positive pitch up. Row vectors."""
    c, s = np.cos(yaw), np.sin(yaw)
    u, v = np.cos(pitch), np.sin(pitch)
    return np.array([[c, s*u, -s*v], [-s, c*u, -c*v], [0., v, u]])


def rotation(bind, turned, pivot, expected):
    """Recover the proper rotation from all vertices, then check the actual pivot.

    The centre of the sampled points can move even for a perfect rotation
    about the joint, because the front of the cornea projects forwards.
    """
    a, b = [p - p.mean(axis=0) for p in (bind, turned)]
    u, _, vt = np.linalg.svd(a.T @ b)
    actual = u @ vt
    face.need(np.linalg.det(actual) > 0, "reflected or invalid globe")
    angle = np.arccos(np.clip((np.trace(actual.T @ expected) - 1.) / 2, -1., 1.))
    return dict(turn_deg=float(np.degrees(angle)),
                pivot_mm=float(np.linalg.norm((bind - pivot) @ actual + pivot - turned, axis=1).max()),
                rigid_mm=float(np.linalg.norm(a @ actual - b, axis=1).max()))


def pivots(world):
    """Eye positions relative to the head in glTF metres, before recentering or rescaling."""
    head = world[face.HEAD]
    return (world[105:107, :3, 3] - head[:3, 3]) @ head[:3, :3]


def exposure(head, pose, side):
    """Read skin, globe and inner corner independently along each anterior ray."""
    cx = 32.1 if side == "L" else -32.1
    lo, hi = (cx - 18., 1670.3), (cx + 18., 1706.3)

    def trace(name):
        p = pose[name]
        face.need(np.isfinite(p).all(), f"non-finite {name}")
        return face.foremost(p, head.meshes[name].faces, lo, hi, (STEP, STEP))

    skin = np.minimum.reduce([trace(name) for name in head.skin])
    globe, pink = trace("globe_" + side), trace("corner_" + side)
    # Count even the white behind the corner for the lid coverage test.
    return globe < skin, (pink < skin) & (pink < globe)


def areas(mask, corner, opened, pink, close, tight):
    """No action in these clips should expose the globe beyond the resting lid."""
    padded = np.pad(opened, 1)
    w, z = opened.shape
    rim = np.logical_or.reduce([padded[i:i+w, j:j+z] for i in range(3) for j in range(3)])

    def area(hits):
        return int(np.count_nonzero(hits)) / (1 / STEP)**2

    out = dict(outside_mm2=area(mask & ~rim))
    if close == tight == 0:
        out.update(lost_mm2=area(opened & ~mask), corner_change_mm2=area(pink ^ corner))
    if close == 1:
        out["shut_mm"] = int(mask.sum(axis=1).max()) * STEP
    return out


def faults(metrics):
    for name, value in metrics.items():
        limit = LIMITS[name]
        if not np.isfinite(value) or value > limit:
            yield f"{name} {value:.5g} exceeds {limit:g}"


def report(path, clip):
    raw = clip.read_bytes()
    study = json.loads(raw)
    face.need(study["easing"] == "linear", "expected linear study")
    head = face.Head(path)
    for side, joint in JOINT.items():
        face.need(head.nodes[joint]["name"] == "eye." + side, "wrong eye joint")
    head.names = [*head.skin, "globe_L", "globe_R", "corner_L", "corner_R"]
    rest = head.rest()
    centres = pivots(np.linalg.inv(head.bind))
    unit = np.linalg.norm(centres[0] - centres[1]) / 64.2
    offsets = (centres - centres.mean(axis=0)) / unit
    anchors = np.column_stack([offsets[:, 0], -offsets[:, 2], offsets[:, 1]]) + face.EYES
    commands = {s: schedule(study["keys"], s, head.times) for s in JOINT}
    start = {s: exposure(head, rest, s) for s in JOINT}
    for side, (opened, pink) in start.items():
        face.need(opened.any() and pink.any(), f"missing visible globe or inner corner on {side}")
    rows, failures = [], []
    for key, time in enumerate(head.times):
        pose = head.pose(key)
        joints = pivots(head.skeleton(key))
        for i, side in enumerate(JOINT):
            name = "globe_" + side
            yaw, pitch, close, tight = next(commands[side])
            metrics = rotation(rest[name], pose[name], anchors[i], intended(yaw, pitch))
            # Head.pose removes common joint motion. Check that separately.
            drift = float(np.linalg.norm(joints[i] - centres[i]) / unit)
            metrics["pivot_mm"] = max(drift, metrics["pivot_mm"])
            metrics.update(areas(*exposure(head, pose, side), *start[side], close, tight))
            rows.append(dict(time_s=float(time), side=side, yaw_rad=yaw, pitch_rad=pitch,
                             closure=close, **metrics))
            failures.extend(f"{time:g}s {side} {error}" for error in faults(metrics))
    return dict(file=path.name, sha256=hashlib.sha256(path.read_bytes()).hexdigest(),
                clip=clip.name, clip_sha256=hashlib.sha256(raw).hexdigest(),
                source={k: head.extras[k] for k in ("id", "model", "shapeBasis", "portrait")},
                samples=len(head.times), spacing_mm=STEP, scale_m_per_mm=float(unit),
                frame="head, 64.2 mm between eye joints", limits=LIMITS,
                poses=rows, failures=failures, passed=not failures)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--limits", action="store_true", help="expect the gaze-limits clip")
    parser.add_argument("paths", type=Path, nargs="+")
    args = parser.parse_args()
    clip = Path(__file__).with_name("gaze-limits.json" if args.limits else "lid-motion.json")
    failed = False
    for path in args.paths:
        try:
            result = report(path, clip)
            line = json.dumps(result, allow_nan=False)
        except (OSError, ValueError, KeyError, IndexError, face.Fault, np.linalg.LinAlgError) as err:
            result = dict(file=path.name, passed=False, failures=[str(err)])
            line = json.dumps(result)
        print(line, flush=True)
        failed |= not result["passed"]
    return int(failed)


if __name__ == "__main__":
    raise SystemExit(main())
