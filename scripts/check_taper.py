"""Measure the fitted limb sections and abdominal midline of a grey GLB.

python3 -B scripts/check_taper.py body.glb measurements.json
Use the inspection surface and the same person's people measure --json.
All lengths are in body metres. The axes are animation joint spans.
"""
import argparse
from hashlib import sha256
import json
from math import dist
from pathlib import Path

import numpy as np

import check_tapes as tape
from check_motion_surface import Export
from check_profile import meridian


def require(ok, why):
    if not ok:
        raise ValueError(why)


def unit(v):
    d = np.linalg.norm(v)
    require(np.isfinite(d) and d > 0, "missing or non-finite axis")
    return v / d


def ring(points, faces, origin, normal, side):
    """Use the oriented loop enclosing the axis, even if the plane cuts the torso too."""
    # Keep the shared contour reader fast on a dense longitudinal series.
    used, local = np.unique(faces, return_inverse=True)
    cut = dict(origin_m=origin, normal=normal)
    paths = tape.section(points[used].tolist(), local.reshape(-1, 3).tolist(), cut, with_edges=True)
    require(len(paths) == 1, f"expected one enclosing loop, found {len(paths)}")
    path, edges = paths[0]
    # Project anatomical lateral into the plane, then complete an orthonormal
    # frame with the second axis pointing posteriorly. Report signed extents
    # relative to the joint line, preserving displacement of the whole ring.
    outward = unit(np.array([1., 0., 0.]) - normal * normal[0])
    back = np.cross(normal, outward)
    require(back[1] > 0., "reversed joint span")
    crossing = np.array([points[used[i]] * (1.-t) + points[used[j]] * t for i, j, t in edges])
    uv = (crossing - origin) @ np.column_stack([outward * side, back])
    low, high = uv.min(0), uv.max(0)
    require((low < 0.).all() and (high > 0.).all(), "axis is outside the ring")
    return dict(width_m=high[0]-low[0], depth_m=high[1]-low[1],
                medial_m=-low[0], lateral_m=high[0], anterior_m=-low[1], posterior_m=high[1],
                area_m2=tape.area(path), contour_m=tape.perimeter(path), tape_m=tape.perimeter(tape.hull(path)))


def series(points, faces, start, end, side, stations):
    """Five-percent steps, with the exact survey planes interleaved."""
    normal = unit(start - end)
    d = (points - start) @ normal
    bounds = d[faces]
    lo, hi = bounds.min(1), bounds.max(1)
    for percent in sorted(set(range(5, 100, 5)) | stations.keys()):
        t = percent / 100
        origin = start + (end - start) * t
        level = (origin - start) @ normal
        # Overselect at near-coincident cuts. The shared reader makes
        # the final half-open edge decision in the actual plane.
        selected = faces[(lo <= level+1e-12) & (hi >= level-1e-12)]
        section = ring(points, selected, origin, normal, side)
        yield dict(fraction=t, origin_m=origin.tolist(), normal=normal.tolist(),
                   name=stations.get(percent), **section)


def midline(points, faces):
    """Recess of the centre relative to two nearby paths at matching heights.

    Keep the navel in the profile and report the median separately from the peak.
    The 15 mm offsets and heights are scaled with stature from the 1.8 m chart.
    """
    scale = np.ptp(points[:, 2]) / 1.8
    require(np.isfinite(scale) and scale > 0., "zero stature")
    heights = np.arange(1.03, 1.281, .005)*scale + points[:, 2].min()
    # meridian expects glTF axes (X, up, forward).
    xyz = np.column_stack([points[:, 0], points[:, 2], -points[:, 1]])
    delta = .015 * scale
    a, centre, b = [meridian(xyz, faces, x, heights) for x in (-delta, 0., delta)]
    recess = .5 * (a + b) - centre
    return dict(offset_m=float(delta), heights_m=heights.tolist(), recess_m=recess.tolist(),
                median_m=float(np.median(recess)), maximum_m=float(recess.max()))


def verify_station(row, station, measured):
    name = row["name"]
    require(station["name"] == name and station["side"] == name.split(".")[0]
            and station["method"] == "convex_hull_of_enclosing_section", f"wrong site {name}")
    for key in ("origin_m", "normal"):
        require(dist(row[key], station["plane"][key]) < 1e-6, f"wrong {key} at {name}")
    try:
        tape.check_availability(station, measured)
    except AssertionError as err:
        raise ValueError(f"inconsistent section or tape at {name}") from err
    target = station["ring"]
    require(target is not None, f"missing measurement {name}")
    row.update(tape_error_m=row["tape_m"]-measured, area_error_m2=row["area_m2"]-target["area_m2"],
               contour_error_m=row["contour_m"]-target["contour_m"], missing=station["reason"])
    require(not tape.failed_cut(row), f"cannot reproduce {name} in the delivered triangles")


def analyse(file, measurements):
    model = Export(file)
    meta = model.doc["asset"]["extras"]
    require(not model.doc.get("images") and not model.targets, "expected inspection surface")
    require(measurements["schema"] == "frankenpeople.measurements/1"
            and measurements["posture"] == "fitted_bind", "wrong measurement frame")
    for key, other in (("id", "id"), ("model", "model"), ("shapeBasis", "basis_sha256")):
        require(meta[key] == measurements[other], f"different {key} in measurements and GLB")
    stations = {s["name"]: s for s in measurements["sections"]}
    require(len(stations) == len(measurements["sections"]), "duplicate survey station")
    points = model.vertices[:, [0, 2, 1]] * [1., -1., 1.]
    joints = np.linalg.inv(model.binds)[:, [0, 2, 1], 3] * [1., -1., 1.]
    require(np.isfinite(points).all() and np.isfinite(joints).all(), "non-finite bind geometry")
    result = dict(file=file.name, sha256=sha256(model.blob).hexdigest(), id=meta["id"],
                  model=meta["model"], basis_sha256=meta["shapeBasis"], posture="fitted_bind",
                  midline=midline(points, model.faces), limbs={})
    indices = {model.nodes[j]["name"]: j for j in model.joints}
    require(len(indices) == len(model.joints), "ambiguous joint name")
    for prefix, sign, suffix in [("left", 1, "L"), ("right", -1, "R")]:
        for limb, ends, sites in [
            ("forearm", ("lowerarm01", "wrist"), {30: "forearm", 94: "wrist"}),
            ("calf", ("lowerleg01", "foot"), {32: "calf", 90: "ankle"}),
        ]:
            a, b = (joints[indices[k+"."+suffix]] for k in ends)
            names = {i: prefix+"."+k+"_m" for i, k in sites.items()}
            rows = list(series(points, model.faces, a, b, sign, names))
            for row in rows:
                name = row["name"]
                if name:
                    verify_station(row, stations[name], measurements["values"][name])
            result["limbs"][prefix+"."+limb] = rows
    return result


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("surface", type=Path)
    parser.add_argument("measurements", type=Path)
    args = parser.parse_args()
    raw = args.measurements.read_bytes()
    try:
        reply = json.loads(raw)
    except ValueError as err:
        parser.error(f"invalid measure JSON in {args.measurements.name} ({err})")
    require(reply["ok"] and reply["command"] == "measure", "expected successful measure --json")
    data = analyse(args.surface, reply["data"])
    data.update(measurement_sha256=sha256(raw).hexdigest(), passed=True)
    print(json.dumps(data, allow_nan=False))


if __name__ == "__main__":
    if not __debug__:
        raise RuntimeError("enable assertions for GLB checks")
    main()
