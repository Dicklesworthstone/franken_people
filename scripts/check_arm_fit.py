"""Measure the fitted elbow and mid-arm in the delivered anatomy GLB.

python3 scripts/check_arm_fit.py target/release/people out/arm-fit --jobs 3

Read the bind coordinates and inverse binds, before posing and skinning.
Use an independent rigid placement of each reference humerus. Check both
ends of the line through its distal extremes and require at least 4 mm
more width across the elbow. The atlas can dent bone to fit under skin,
so measuring only the delivered bone would give a false pass.
"""
import argparse
from concurrent.futures import ProcessPoolExecutor
from hashlib import sha256
import json
from pathlib import Path
import struct
import subprocess

import numpy as np

from check_elbows import ADULTS
from check_face import Fault, File, need


EXTRA = {
    "w50": "28y woman 175cm 50kg",
    "w55": "28y woman 188cm 55kg 18% body fat",
    "w48": "25y woman 175cm 48kg 14% body fat",
    "m58": "28y man 178cm 58kg",
    "m58lean": "28y man 178cm 58kg 7% body fat",
    "m45": "28y man 160cm 45kg 7% body fat",
    "m78lean": "28y man 178cm 78kg 8% body fat",
    "w60lean": "26y woman 165cm 60kg 15% body fat",
    "m100lean": "28y man 178cm 100kg 10% body fat",
    "w100": "26y woman 165cm 100kg",
}
GRID = {**ADULTS, **EXTRA}
MIN_EXTRA_MM = 4.
MAX_SHIFT_MM = 2.
DRAWN_M = 1.8
FAULTS = (Fault, OSError, ValueError, TypeError, IndexError, KeyError,
          struct.error, subprocess.TimeoutExpired)


def unit(v):
    n = np.linalg.norm(v)
    need(np.isfinite(n) and n > 1e-10, "zero or invalid section axis")
    return v / n


def section(triangles, centre, direction):
    """First exit each way from an interior point, in metres."""
    need(triangles.ndim == 3 and triangles.shape[1:] == (3, 3)
         and np.isfinite(triangles).all(), "invalid section mesh")
    u = unit(direction)
    a, b, c = triangles.transpose(1, 0, 2)
    ab, ac = b-a, c-a
    h = np.cross(u, ac)
    det = np.sum(ab*h, axis=1)
    keep = abs(det) > 1e-14
    r = centre-a[keep]
    k = np.cross(r, ab[keep])
    x = np.sum(r*h[keep], axis=1)/det[keep]
    y = (k @ u)/det[keep]
    t = np.sum(ac[keep]*k, axis=1)/det[keep]
    hit = t[(x >= -1e-10) & (y >= -1e-10) & (x+y <= 1+1e-10)]
    need((hit < 0).any() and (hit > 0).any(), "incomplete section through skin")
    return np.array([-hit[hit < 0].max(), hit[hit > 0].min()])


def arm_faces(f, primitive, joints, suffix, n, faces):
    """An adjacent torso or a more distant arm cannot close an open section."""
    names = ["upperarm01", "upperarm02", "lowerarm01", "lowerarm02", "wrist"]
    indices = [joints.index(name+"."+suffix) for name in names]
    draw = primitive["attributes"]
    bones, weights = (f.table(draw[k]) for k in ("JOINTS_0", "WEIGHTS_0"))
    need(bones.shape == weights.shape == (n, 4) and np.isfinite(weights).all()
         and bones.min() >= 0 and bones.max() < len(joints)
         and weights.min() >= 0 and np.allclose(weights.sum(axis=1), 1.),
         "invalid envelope weights")
    arm = (np.isin(bones, indices)*weights).sum(axis=1) > 0.5
    local = faces[arm[faces].all(axis=1)]
    need(len(local), "missing arm faces")
    return local


def breadth(triangles, free, placed, shoulder, elbow):
    up = unit(shoulder-elbow)
    across = unit(np.cross([0., 0., -1.], up))
    need(free.shape == placed.shape and len(free) >= 2
         and np.isfinite(placed).all(), "invalid distal bone")
    lateral = (free-elbow) @ across
    need(lateral.min() < 0 < lateral.max(), "incomplete distal bone")
    ends = [lateral.argmin(), lateral.argmax()]
    a, b = free[ends]
    fitted_mm = float(np.linalg.norm(placed[ends[1]]-placed[ends[0]])*1000)
    dent = float(np.linalg.norm(placed-free, axis=1).max()*1000)
    bone_mm = float(np.linalg.norm(b-a)*1000)
    halves = section(triangles, (a+b)/2, b-a)*1000
    cover = halves - bone_mm/2
    centre = (shoulder+elbow)/2
    diameters = [float(section(triangles, centre, axis).sum()*1000)
                 for axis in (across, np.cross(up, across))]
    extra = float(cover.sum())
    return dict(humerus_mm=bone_mm, fitted_humerus_mm=fitted_mm, distal_shift_mm=dent,
                elbow_mm=float(halves.sum()), extra_mm=extra,
                cover_mm=cover.tolist(), mid_arm_mm=diameters,
                passed=bool(cover.min() > 0 and extra >= MIN_EXTRA_MM and dent < MAX_SHIFT_MM))


def read_mesh(f, node, name):
    need(not ({"matrix", "translation", "rotation", "scale"} & node.keys()),
         f"unexpected transform on {name}")
    primitive, = f.doc["meshes"][node["mesh"]]["primitives"]
    points = f.table(primitive["attributes"]["POSITION"]).astype(float)
    faces = f.table(primitive["indices"]).reshape(-1, 3)
    need(points.ndim == 2 and points.shape[1] == 3 and len(faces)
         and np.isfinite(points).all() and np.issubdtype(faces.dtype, np.integer)
         and faces.min() >= 0 and faces.max() < len(points), f"invalid {name} mesh")
    return points, faces, primitive


def humeri(path, digest):
    """Read unpressed end shapes from the project's own reference export."""
    f = File(path)
    need(f.doc["asset"]["extras"]["digest"] == digest, "wrong reference anatomy pack")
    result = {}
    for node in f.doc["nodes"]:
        name = node["extras"]["id"]
        need(name not in result and "skin" not in node, "expected a single source bone per side")
        points, faces, _ = read_mesh(f, node, name)
        result[name] = points, faces
    need(set(result) == {"HUMERUS_L", "HUMERUS_R"}, "missing reference humerus")
    return result


def stations(pack):
    # Original stations are Z-up millimetres. GLBs are Y-up metres.
    need(pack[:8] == b"SCLBODY4", "unknown body pack")
    size, = struct.unpack_from("<I", pack, 8)
    doc = json.loads(pack[12:12+size])
    stations = {name: np.array([x, z, -y])/1000 for name, _, (x, y, z), _ in doc["joints"]}
    need(len(stations) == len(doc["joints"]), "duplicate joint in body basis")
    return stations


def distal(source, placed, draw, fit, scale):
    """The last 50 mm lie inside the rigid distal 30 percent of the shaft."""
    need(source.shape == placed.shape and source.ndim == 2 and source.shape[1] == 3
         and np.isfinite(source).all() and np.isfinite(placed).all(), "wrong humerus correspondence")
    need(0. < scale < np.inf, "invalid bone scale")
    first, tip = draw
    upper, elbow = fit
    a, b = unit(first-tip), unit(upper-elbow)
    near = np.linalg.norm(source-tip, axis=1) < 0.050
    need(near.sum() >= 2 and 0.050 < 0.3*np.linalg.norm(first-tip), "no distal section")
    # Minimal rotation between the two shafts, then uniform bone scale
    # about the distal joint. No displacement inferred from fitted skin.
    v = np.cross(a, b)
    need(1.+a@b > 1e-8, "reversed shaft")
    p = (source[near]-tip)*scale
    q = np.cross(v, p)
    free = elbow + p + q + np.cross(v, q)/(1.+a@b)
    return free, placed[near]


def measure(path, atlas_sha256, source, rig, request):
    f = File(path)
    doc = f.doc
    extra = doc["asset"]["extras"]
    need(extra["digest"] == atlas_sha256, "wrong anatomy pack")
    registration = extra["registration"]
    skin, = doc["skins"]
    joints = [doc["nodes"][i]["name"] for i in skin["joints"]]
    matrices = f.table(skin["inverseBindMatrices"]).reshape(-1, 4, 4).transpose(0, 2, 1)
    need(len(matrices) == len(joints) == len(set(joints)), "ambiguous bind frame")
    need(np.isfinite(matrices).all() and np.allclose(matrices[:, :3, :3], np.eye(3))
         and np.allclose(matrices[:, 3], [0, 0, 0, 1]), "expected translated inverse binds")
    pivots = dict(zip(joints, -matrices[:, :3, 3].astype(float)))
    parts = {}
    for node in doc["nodes"]:
        if "mesh" not in node:
            continue
        name = node["extras"]["id"]
        if name not in ("FP", "HUMERUS_L", "HUMERUS_R"):
            continue
        need(name not in parts and node["skin"] == 0, f"wrong skin or duplicate {name}")
        parts[name] = read_mesh(f, node, name)

    need(set(parts) == {"FP", "HUMERUS_L", "HUMERUS_R"}, "incomplete overlay")
    points, faces, envelope = parts["FP"]
    height_m = float(np.ptp(points[:, 1]))
    words = request.split()
    female = "woman" in words
    need(female != ("man" in words), "expected an adult arm study")
    stature, = [float(w[:-2])/100 for w in words if w.endswith("cm")]
    need(height_m > 0 and abs(height_m-stature) < 1.e-5, "wrong adult stature")
    # The independent placement uses the adult proportions of this atlas.
    scale = stature/DRAWN_M * (0.95 if female else 1.)
    rows = {}
    for suffix in ("L", "R"):
        names = ["upperarm01."+suffix, "lowerarm01."+suffix]
        draw = [rig[k] for k in names]
        shoulder, elbow = fit = [pivots[k] for k in names]
        triangles = points[arm_faces(f, envelope, joints, suffix, len(points), faces)]
        key = "HUMERUS_"+suffix
        bone, topology = source[key]
        need(np.array_equal(topology, parts[key][1]), f"wrong correspondence for {key}")
        free, placed = distal(bone, parts[key][0], draw, fit, scale)
        rows[suffix] = breadth(triangles, free, placed, shoulder, elbow)
    return dict(sha256=sha256(f.data).hexdigest(), registration=registration,
                height_m=height_m, sides=rows, passed=all(r["passed"] for r in rows.values()))


def export(program, path, *args):
    cmd = [str(program), "anatomy", *args, "--layer", "bone", "--search", "HUMERUS",
           "-o", str(path), "--json"]
    run = subprocess.run(cmd, capture_output=True, text=True, timeout=300)
    return dict(command=cmd, export_exit=run.returncode, stderr=run.stderr[:600])


def sample(job):
    program, folder, name, digest, reference, rig = job
    path = folder/(name+".glb")
    row = dict(name=name, request=GRID[name], passed=False)
    try:
        row.update(export(program, path, GRID[name], "--overlay"))
        if not row["export_exit"]:
            row.update(measure(path, digest, reference, rig, GRID[name]))
    except FAULTS as e:
        row["error"] = str(e) or repr(e)
    return row


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("program", type=Path)
    parser.add_argument("out", type=Path)
    parser.add_argument("--jobs", type=int, default=2, choices=range(1, 9))
    args = parser.parse_args()
    folder, program = args.out.resolve(), args.program.resolve(strict=True)
    assets = Path(__file__).resolve().parents[1]/"assets"
    digest = sha256((assets/"anatomy.fpsolid").read_bytes()).hexdigest()
    body = (assets/"body.fpsolid").read_bytes()
    folder.mkdir(parents=True)
    ref = folder/"reference.glb"
    original = {}
    report = dict(program_sha256=sha256(program.read_bytes()).hexdigest(),
                  reader_sha256=sha256(Path(__file__).read_bytes()).hexdigest(),
                  anatomy_sha256=digest, body_sha256=sha256(body).hexdigest(),
                  reference=original, min_extra_mm=MIN_EXTRA_MM, max_shift_exclusive_mm=MAX_SHIFT_MM,
                  expected=len(GRID), rows=[], passed=False)
    try:
        rig = stations(body)
        original.update(export(program, ref, "--reference"))
        need(original["export_exit"] == 0, "reference export failed")
        original["sha256"] = sha256(ref.read_bytes()).hexdigest()
        source = humeri(ref, digest)
        jobs = ((program, folder, name, digest, source, rig) for name in GRID)
        with ProcessPoolExecutor(args.jobs) as pool:
            for row in pool.map(sample, jobs):
                print(json.dumps(row, allow_nan=False), flush=True)
                report["rows"].append(row)
    except FAULTS as e:
        report["error"] = str(e) or repr(e)
    rows = report["rows"]
    report["passed"] = len(rows) == len(GRID) and all(r["passed"] for r in rows)
    report["exit"] = int(not report["passed"])
    with (folder/"arm-fit.json").open("x") as out:
        json.dump(report, out, indent=2, allow_nan=False)
    return report["exit"]


if __name__ == "__main__":
    raise SystemExit(main())
