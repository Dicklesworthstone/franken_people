"""Measure the drawn vertebrae, their joints and the ribs, from the finished atlas alone.

python3 scripts/check_spine.py assets/anatomy.fpsolid out/spine.json
Requires NumPy. Every size is measured on the mesh: heights and widths from its points, the canal with
rays from its middle. Only the place and the lean of each level come from tools/sculpt/spine.py.
Published sizes are the means of Panjabi and others 1991 and 1992, worked back from tables 1 and 2 of
Tan, Teo and Chua 2004 (docs/references.md). Our man is 1.80 m tall, so 5 % is added before comparing.
Then two levels are swapped in memory, and the check has to refuse them. With --people target/release/people
it also exports four people in ten poses each, up to the ends of the range of the spine and neck.
Prints one JSON line per level and a summary, and saves both.
"""
import argparse
from concurrent.futures import ProcessPoolExecutor
import hashlib
import json
from pathlib import Path
import struct
import subprocess
import sys
import zlib

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "tools"))
from check_arms import distance, near, read
from sculpt.spine import GROWN, ORDER, SIZES, column
from triangle_gap import closest

SHARE = .10
GAP_MM = (1., 3.)
CUT_MM = .3
LEVELS = [n for n in ORDER if n in SIZES]
CHAIN = ["SACRUM", *ORDER]
PEOPLE = {"man": "28y man 180cm 78kg", "woman": "26y woman 165cm 60kg", "heavy": "28y man 178cm 130kg", "boy": "8y boy 128cm 26kg"}
# The ends of the rig's range about every axis, and three presets.
POSES = {
    "stand": ["stand"], "seated": ["seated"], "squat": ["squat"], "bent": ["stand", "spine=65"], "back": ["stand", "spine=-28"],
    "lean": ["stand", "lean=35"], "twist": ["stand", "twist=50"], "down": ["stand", "neck=55"], "up": ["stand", "neck=-50"],
    "both": ["stand", "spine=40", "lean=20", "twist=-30"],
}
KEYS = ("width_up", "width_low", "depth_up", "depth_low", None, "height_back", "canal_width", "canal_depth")


def load(path):
    """Points in millimetres and triangles of every part."""
    raw = path.read_bytes()
    if raw[:8] != b"SCLANAT2":
        raise SystemExit("expected an atlas")
    start = 12 + struct.unpack_from("<I", raw, 8)[0]
    parts = {}
    for p in json.loads(zlib.decompress(raw[12:start]))["parts"]:
        data = zlib.decompress(raw[start + p["offset"]:start + p["offset"] + p["length"]])
        n = p["vertices"]
        parts[p["id"]] = (np.frombuffer(data, "<i4", 3 * n).reshape(-1, 3) / 1000.,
                          np.frombuffer(data, "<u2", offset=12 * n).reshape(-1, 3).astype(int))
    return parts, hashlib.sha256(raw).hexdigest()


def local(points, frame):
    """Left, back and up from the middle of the body."""
    y, z = points[:, 1] - frame.y, points[:, 2] - frame.z
    return np.stack([points[:, 0], y * frame.c - z * frame.s, y * frame.s + z * frame.c], 1)


def ray(p, f, start, way):
    """Distance from a point to the first triangle in a direction."""
    a, b, c = (p[f[:, i]] for i in range(3))
    u, v = b - a, c - a
    h = np.cross(way, v)
    det = (u * h).sum(1)
    det[abs(det) < 1e-12] = np.nan
    s = start - a
    q = np.cross(s, u)
    x, y, t = (s * h).sum(1) / det, (q @ way) / det, (v * q).sum(1) / det
    hit = t[(x >= 0) & (y >= 0) & (x + y <= 1) & (t > 1e-6)]
    return float(hit.min()) if len(hit) else float("nan")


def measure(name, mesh, frame):
    p, f = local(mesh[0], frame), mesh[1]
    front, back = p[abs(p[:, 0]) < 3], SIZES[name]
    half, deep = (back[4] + back[5]) * GROWN / 4, (back[2] + back[3]) * GROWN / 4
    canal = back[7] * GROWN
    # The plates are widest in the front half of the body. Pedicles and side processes start behind it.
    body = p[(p[:, 1] < 0) & (abs(p[:, 0]) < max(back[0], back[1]) * GROWN * .75)]
    def rim(side):
        return 2 * abs(body[body[:, 2] * side > half * .6][:, 0]).max()
    def depth(side):
        middle = front[(front[:, 1] < deep + 2) & (front[:, 2] * side > half * .5)]
        return float(np.ptp(middle[:, 1]))
    wall = front[(abs(front[:, 1] - deep) < 5)]
    wall = wall[wall[:, 1] < deep + 1]
    lead = front[front[:, 1] < -deep * .6]
    rise = 0. if name[0] == "C" else half * .25
    middle = np.array([0., deep + canal / 2, rise])
    sizes = {
        "width_up": rim(1), "width_low": rim(-1), "depth_up": depth(1), "depth_low": depth(-1),
        "height_front": float(np.ptp(lead[:, 2])), "height_back": float(np.ptp(wall[:, 2])),
        "canal_width": ray(p, f, middle, np.array([1., 0, 0])) + ray(p, f, middle, np.array([-1., 0, 0])),
        "canal_depth": ray(p, f, middle, np.array([0, 1., 0])) + ray(p, f, middle, np.array([0, -1., 0]))}
    return {k: float(v) if np.isfinite(v) else None for k, v in sizes.items()}


def wrong(name, sizes):
    """Sizes that differ from the survey by more than the allowed share."""
    out = {}
    for key, value in zip(KEYS, SIZES[name]):
        if key is None:
            continue
        if sizes[key] is None or not np.isfinite(sizes[key]):
            out[key] = None
        elif abs(error := sizes[key] / (value * GROWN) - 1) > SHARE:
            out[key] = error
    return out


def within(q, p, f):
    """Which points q lie in a closed solid: a ray upwards leaves it once more than it enters. The solid
    leans by an odd amount, so that no ray meets an edge."""
    lean = np.array([[1, 0, 0], [0, 1, 0], [.0127113, .0093177, 1]])
    q, p = q @ lean, p @ lean
    t = p[f]
    t = t[((t[:, :, :2].max(1) >= q[:, :2].min(0)) & (t[:, :, :2].min(1) <= q[:, :2].max(0))).all(1) & (t[:, :, 2].max(1) > q[:, 2].min())]
    out = np.zeros(len(q), int)
    a, u, v = t[:, 0], t[:, 1] - t[:, 0], t[:, 2] - t[:, 0]
    area = u[:, 0] * v[:, 1] - u[:, 1] * v[:, 0]
    a, u, v, area = (w[abs(area) > 1e-12] for w in (a, u, v, area))
    for k in range(0, len(q), 256):
        x, y, z = (q[k:k + 256, None, i] - a[None, :, i] for i in range(3))
        r, s = (x * v[:, 1] - y * v[:, 0]) / area, (y * u[:, 0] - x * u[:, 1]) / area
        out[k:k + 256] = ((r > 0) & (s > 0) & (r + s < 1) & (r * u[:, 2] + s * v[:, 2] > z)).sum(1)
    return out % 2 == 1


def cut(one, two):
    """How deep a point of either solid lies inside the other, in millimetres."""
    lo = np.maximum(one[0].min(0), two[0].min(0))
    hi = np.minimum(one[0].max(0), two[0].max(0))
    deep = 0.
    for (p, _), (q, g) in ((one, two), (two, one)):
        some = p[((p >= lo) & (p <= hi)).all(1)]
        some = some[within(some, q, g)] if len(some) else some
        if len(some):
            deep = max(deep, float(distance(some, q, near(q, g, lo - 12, hi + 12)).max()))
    return deep


def patch(mesh, at, normal):
    """The triangles of a flat joint face: near its middle and turned towards the other bone."""
    p, f = mesh
    a, b, c = (p[f[:, i]] for i in range(3))
    n = np.cross(b - a, c - a)
    n /= np.linalg.norm(n, axis=1, keepdims=True) + 1e-12
    off = (a + b + c) / 3 - at
    flat = f[(np.linalg.norm(off, axis=1) < 6.5) & (n @ normal > .8) & (abs(off @ normal) < 2.5)]
    if len(flat) < 4:
        raise SystemExit("a joint face is missing")
    return flat


def apart(lower, upper, low_face, high_face):
    """Minimum patch distance in mm, negative if a patch vertex is inside the other bone.

    A pair of skew edges can be closer than any vertex to the opposite
    patch. A piercing has zero gap. The separate cut test samples depth.
    """
    (p, f), (q, g) = lower, upper
    a, b = p[low_face], q[high_face]
    count = len(a) * len(b)
    if not count:
        raise ValueError("empty joint face")
    best = float("inf")
    for start in range(0, count, 4096):
        i, j = np.divmod(np.arange(start, min(start + 4096, count)), len(b))
        distances, *_ = closest(a[i], b[j])
        best = min(best, float(distances.min()))
    crossed = within(p[np.unique(low_face)], q, g).any() or within(q[np.unique(high_face)], p, f).any()
    return -best if crossed else best


def joint_status(gaps, limits):
    """Compare unrounded values and preserve containment even when JSON readers lose the sign of -0."""
    return {"joints_outside": {k: v for k, v in gaps.items() if not limits[0] <= v <= limits[1]},
            "joints_with_inside_vertex": [k for k, v in gaps.items() if np.signbit(v)]}


def task(job):
    kind, key, *rest = job
    return kind, key, (measure if kind == "size" else apart if kind == "joint" else cut)(*rest)


def axial(name):
    return name in CHAIN or name.startswith(("STERNUM", "COCCYX", "RIB_", "CARTILAGE_", "DISC_"))


def pairs(parts):
    """Parts of the spine and the cage whose boxes come close."""
    names = [n for n in parts if axial(n)]
    box = {n: (parts[n][0].min(0), parts[n][0].max(0)) for n in names}
    for i, a in enumerate(names):
        for b in names[i + 1:]:
            if ((box[a][0] < box[b][1]) & (box[b][0] < box[a][1])).all():
                yield a, b


def person(exe, folder, who, pose, joints):
    """One exported person: gaps of all joint faces, crossings, and ribs that leave the skin."""
    out = folder / f"{who}-{pose}.glb"
    preset, *angles = POSES[pose]
    run = subprocess.run([exe, "anatomy", PEOPLE[who], "--search", "VERTEBRAE", "--search", "THORACIC_CAGE", "--search",
                          "INTERVERTEBRAL_DISCS", "--search", "PELVIC_RING", "--overlay", "--preset", preset,
                          *(w for a in angles for w in ("--set", a)), "-o", out, "--json"], capture_output=True, text=True)
    row = {"person": who, "pose": pose}
    if run.returncode:
        return {**row, "ok": False, "fault": "export failed: " + (run.stderr or run.stdout)[:300]}
    skin = subprocess.run(["node", Path(__file__).with_name("check_registration.mjs"), out], capture_output=True, text=True)
    if not skin.stdout:
        return {**row, "ok": False, "fault": "no answer about the skin: " + skin.stderr[:300]}
    bare = {r["name"].split(" ")[0]: r["outside"] for r in json.loads(skin.stdout)["records"] if r["outside"]}
    other = {k: bare.pop(k) for k in list(bare) if not axial(k)}
    bones, digest = read(out)
    # A child's bones are smaller, and so is the room between them.
    scale = float(PEOPLE[who].split("cm")[0].split()[-1]) / 180
    gaps = {k: apart(bones[low], bones[high], *f) for k, (low, high, *f) in joints.items()}
    limits = [mm * scale for mm in GAP_MM]
    status = joint_status(gaps, limits)
    deep = {f"{a}-{b}": d for a, b in pairs(bones) if (d := cut(bones[a], bones[b])) > CUT_MM}
    return {**row, "ok": not status["joints_outside"] and not deep and not bare, "gap_mm": [min(gaps.values()), max(gaps.values())],
            "joint_gaps_mm": gaps, "gap_limits_mm": limits, **status,
            "crossings": deep, "outside_skin": bare, "other_bones_outside_skin": other, "sha256": digest}


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("atlas", type=Path)
    parser.add_argument("log", type=Path)
    parser.add_argument("--people", type=Path, help="program that exports posed people")
    parser.add_argument("--jobs", type=int, default=8)
    args = parser.parse_args()
    from sculpt.spine import faces
    parts, digest = load(args.atlas)
    frames, _ = column()
    jobs = [("size", n, n, parts[n], frames[n]) for n in LEVELS]
    jobs += [("size", f"{a} as {b}", b, (parts[a][0] + (0, frames[b].y - frames[a].y, frames[b].z - frames[a].z), parts[a][1]),
              frames[b]) for a, b in (("T4", "T9"), ("T9", "T4"))]
    joints = {}
    for low, high in zip(CHAIN, CHAIN[1:-1]):
        for side in (1, -1):
            at, normal, *_ = faces(frames, "S1" if low == "SACRUM" else low, high, side)
            joints[f"{low}-{high} {'left' if side > 0 else 'right'}"] = (
                low, high, patch(parts[low], np.array(at), np.array(normal)), patch(parts[high], np.array(at), -np.array(normal)))
    jobs += [("joint", key, parts[low], parts[high], *f) for key, (low, high, *f) in joints.items()]
    jobs += [("pair", f"{a}-{b}", parts[a], parts[b]) for a, b in pairs(parts)]
    found = {"size": {}, "joint": {}, "pair": {}}
    people = []
    with ProcessPoolExecutor(args.jobs) as pool:
        for kind, key, value in pool.map(task, jobs, chunksize=2):
            found[kind][key] = value
        if args.people:
            args.log.with_suffix("").mkdir()
            exe = args.people.resolve(strict=True)
            work = [pool.submit(person, exe, args.log.with_suffix(""), who, pose, joints) for who in PEOPLE for pose in POSES]
            for job in work:
                people.append(job.result())
                print(json.dumps(people[-1], allow_nan=False), flush=True)
    rows, refused = [], []
    for key, sizes in found["size"].items():
        swapped = " as " in key
        bad = wrong(key.split(" as ")[-1], sizes)
        if swapped:
            refused.append(bool(bad))
        rows.append({"level": key, **sizes, "outside": bad, "swapped": swapped})
        print(json.dumps(rows[-1], allow_nan=False), flush=True)
    status = joint_status(found["joint"], GAP_MM)
    deep = {k: v for k, v in found["pair"].items() if v > CUT_MM}
    print(json.dumps({"joint_gaps_mm": found["joint"]}, allow_nan=False))
    summary = {"levels": len(LEVELS), "sizes": sum(k is not None for k in KEYS) * len(LEVELS),
               "sizes_outside": sum(len(r["outside"]) for r in rows if not r["swapped"]), "allowed_share": SHARE,
               "joints": len(found["joint"]), "gap_mm": GAP_MM, **status,
               "pairs": len(found["pair"]), "cut_mm": CUT_MM, "crossings": deep, "swaps_refused": refused, "atlas_sha256": digest,
               "people": len(people), "people_passed": sum(r["ok"] for r in people)}
    summary["ok"] = not summary["sizes_outside"] and not status["joints_outside"] and not deep and all(refused) and len(refused) == 2
    summary["ok"] &= summary["people_passed"] == len(people)
    print(json.dumps(summary, allow_nan=False))
    with args.log.open("x") as log:
        json.dump({"summary": summary, "sizes": rows, "joints": found["joint"], "pairs": found["pair"], "people": people},
                  log, indent=1, allow_nan=False)
    raise SystemExit(not summary["ok"])


if __name__ == "__main__":
    main()
