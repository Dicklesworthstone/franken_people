"""Compare glTF shading with area-weighted normals of the actual skinned triangles.

Use --frame 30 for the bottom of a 24 Hz squat. Use --knees to fail
if any shading normal at either knee points through its own surface.
These measurements describe vertex attributes, before lighting.
"""
import argparse
from hashlib import sha256
import json
from pathlib import Path

import numpy as np

from check_motion_surface import Export, interpolate


def unit(v):
    size = np.linalg.norm(v, axis=1)
    assert np.isfinite(size).all() and np.all(size > 0.), "invalid normal"
    return v / size[:, None]


def triangle_normals(points, faces):
    a, b, c = points[faces.T]
    normal = np.cross(b - a, c - a)
    area_sum = np.zeros_like(points)
    for index in faces.T:
        np.add.at(area_sum, index, normal)
    return unit(area_sum)


def shading(model, frame, fraction):
    mesh = model.doc["meshes"][0]
    assert mesh["name"] in ("Fitted surface", "FP · Fitted envelope")
    node, = [n for n in model.nodes if n.get("mesh") == 0]
    assert "weights" not in node, "unexpected node override"
    draw, = mesh["primitives"]
    blend = model.default
    for (_, path), values in model.channels.items():
        if path == "weights":
            blend = values[frame] if fraction == 0. else interpolate(
                values[frame], values[frame+1], fraction, path)
    before = model.normals.copy()
    for w, target in zip(blend, draw.get("targets", []), strict=True):
        assert "NORMAL" in target, "missing normal morph"
        if w:
            delta = model.read(target["NORMAL"])
            assert delta.shape == before.shape
            before += w * delta
    palette = (model.transforms(frame, fraction) @ model.binds)[:, :3, :3]
    after = np.zeros_like(before)
    for joints, weights in zip(model.indices.T, model.weights.T, strict=True):
        after += np.einsum("nij,nj->ni", palette[joints], before) * weights[:, None]
    return unit(after)


def report(cosines):
    angle = np.degrees(np.arccos(np.clip(cosines, -1., 1.)))
    return dict(points=len(angle), reversed=int(np.count_nonzero(cosines <= 0.)),
                p50_deg=float(np.median(angle)), p95_deg=float(np.percentile(angle, 95)),
                max_deg=float(angle.max()))


def measure(model, frame, fraction=0.):
    assert 0 <= frame and 0. <= fraction < 1. and frame+fraction <= len(model.times)-1
    posed, _ = model.skin(frame, fraction)
    geometry = triangle_normals(posed, model.faces)
    cosines = np.einsum("ij,ij->i", shading(model, frame, fraction), geometry)
    result = {"surface": report(cosines)}
    # A radius proportional to bind height. Identify the joint by name and
    # select material points in the bind frame, even on a folded leg.
    radius = np.ptp(model.vertices[:, 1]) * 0.075
    for side in ("L", "R"):
        name = "lowerleg01." + side
        joint, = [i for i in model.joints if model.nodes[i]["name"] == name]
        center = np.linalg.inv(model.binds[joint])[:3, 3]
        region = np.linalg.norm(model.vertices - center, axis=1) < radius
        assert region.any(), name
        result[name] = report(cosines[region])
    return result


def check_outward(result, knees=False):
    for region in ("lowerleg01.L", "lowerleg01.R") if knees else ("surface",):
        assert result[region]["reversed"] == 0, (region, result[region])


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("files", type=Path, nargs="+")
    frames = parser.add_mutually_exclusive_group()
    frames.add_argument("--frame", type=int, default=0, help="zero-based exported frame")
    frames.add_argument("--all-frames", action="store_true", help="check every exported key")
    frames.add_argument("--midpoints", action="store_true", help="every key and half-step")
    checks = parser.add_mutually_exclusive_group()
    checks.add_argument("--knees", action="store_true", help="require outward knee normals")
    checks.add_argument("--outward", action="store_true", help="require outward normals everywhere")
    parser.add_argument("--overlay", action="store_true", help="inspect a static atlas envelope")
    args = parser.parse_args()
    for file in args.files:
        model = Export(file, shared_meshes=["FP · Fitted envelope"] if args.overlay else None)
        digest = sha256(model.blob).hexdigest()
        steps = range(len(model.times)) if args.all_frames or args.midpoints else [args.frame]
        for frame in steps:
            half = args.midpoints and frame+1 < len(model.times)
            for t in (0., .5) if half else (0.,):
                result = measure(model, frame, t)
                print(json.dumps(dict(file=file.name, sha256=digest, frame=frame+t, **result),
                                 allow_nan=False), flush=True)
                if args.knees or args.outward:
                    check_outward(result, knees=args.knees)


if __name__ == "__main__":
    if not __debug__:
        raise RuntimeError("enable assertions for shading checks")
    main()
