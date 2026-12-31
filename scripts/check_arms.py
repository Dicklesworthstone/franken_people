"""Check the bones of the shoulders, arms and hands in exported people, from the files alone.

python3 scripts/check_arms.py target/release/people out/arms
Requires NumPy, and Node for the skin. The folder must be new. Five people take ten poses each.
Use --elbows for full forearm turns at five bends instead of the general arm check.
Every file has to hold each bone once, closed and the right way out. Neighbouring bones may not
cross, radius and ulna have to stay in touch at both ends, and no point may leave the skin. Then
the script damages one good export in memory in six ways and requires each copy to be refused.
Prints one JSON line per file and a summary, and saves both in arms.json. "passed" includes files with
a fault that is listed below as known, "clean" does not.
"""
import argparse
from concurrent.futures import ProcessPoolExecutor
import hashlib
import json
from pathlib import Path
import re
import struct
import subprocess

import numpy as np

PEOPLE = {
    "man": "28y man 180cm 78kg", "woman": "26y woman 165cm 60kg", "thin": "28y woman 175cm 50kg",
    "heavy": "28y man 178cm 130kg", "boy": "8y boy 128cm 26kg",
}


def both(left, right=None):
    """Angles for each arm, a little away from the trunk."""
    sides = (("left", left), ("right", left if right is None else right))
    return ["stand"] + [f"{s}.{k}={v}" for s, a in sides for k, v in {"abduct": 15, **a}.items()]


FIST = {"thumb": 40, "index": 90, "middle": 90, "ring": 90, "little": 90}
POSES = {
    "stand": ["stand"], "seated": ["seated"], "reach": ["reach"], "a-pose": ["a-pose"],
    "turned": both({"pronate": -75}, {"pronate": 80}),
    "bent": both({"elbow": 90, "pronate": -75}, {"elbow": 90, "pronate": 80}),
    "closed": both({"elbow": "stop", "pronate": -40}, {"elbow": 120, "pronate": 40}),
    "wrist": both({"wrist": 30}, {"wrist": -30}),
    "raised": both({"abduct": 90, "pronate": 30}, {"shoulder": 90, "elbow": 30}),
    "fist": both(FIST, {**FIST, "pronate": 40}),
}
# Both palms at both limits on each side. Use the same bends as check_elbows.
ELBOWS = {
    f"bend-{angle}-L{left:+}-R{right:+}": both({"elbow": angle, "pronate": left}, {"elbow": angle, "pronate": right})
    for angle in (0, 45, 90, 120, "stop")
    for left, right in ((-75, 80), (80, -75))
}
# Leave the remaining raised-arm and fist faults visible. A listed fault
# must still occur on the exports, or the summary fails until it is removed.
SKIN_FAULT = {"raised": "fp-tzw", "fist": "fp-fv1h"}
CROSS_FAULT = {("thin", "fist"): "fp-fv1h"}
FINGERS = range(2, 6)
WRIST = ["SCAPHOID", "LUNATE", "TRIQUETRUM", "PISIFORM", "TRAPEZIUM", "TRAPEZOID", "CAPITATE", "HAMATE"]
HAND = WRIST + [f"METACARPAL_{i}" for i in range(1, 6)] + [f"PROXIMAL_PHALANX_{i}" for i in range(1, 6)] + [
    f"MIDDLE_PHALANX_{i}" for i in FINGERS] + [f"DISTAL_PHALANX_{i}" for i in range(1, 6)]
ARM = ["CLAVICLE", "SCAPULA", "HUMERUS", "ULNA", "RADIUS"]
SMALL = ["OUTER_SESAMOID", "INNER_SESAMOID"]
FREE = re.compile(r"(RADIUS|ULNA|CLAVICLE)_[LR]|STERNUM|[LTC]\d+|(RIB|CARTILAGE)_\d+_[LR]")
# A disc hangs between two bones, on a skin of its own.
HUNG = re.compile(r"DISC_[LTC]\d+")
KIND = {5121: "u1", 5123: "<u2", 5125: "<u4", 5126: "<f4"}
# Bones are drawn to a third of a millimetre. Anything deeper is a crossing.
CROSS_MM = .5
# Share of points at which rays may disagree because one of them meets an edge of the skin.
UNDECIDED = 1e-4
# Farther apart than this, two bones do not touch and nothing is measured.
REACH_MM = 6.
# The drawing leaves 4.2 mm between the hollow head of the radius and the humerus, the widest of these joints.
TOUCH_MM = 5.


class Fault(Exception):
    pass


def need(condition, message):
    if not condition:
        raise Fault(message)


def turn(q):
    x, y, z, w = np.asarray(q, float) / np.linalg.norm(q)
    return np.array([[1-2*(y*y+z*z), 2*(x*y-w*z), 2*(x*z+w*y)],
                     [2*(x*y+w*z), 1-2*(x*x+z*z), 2*(y*z-w*x)],
                     [2*(x*z-w*y), 2*(y*z+w*x), 1-2*(x*x+y*y)]])


def read(path):
    """Every bone of a file as posed points in millimetres and triangles, by its name."""
    data = path.read_bytes()
    magic, version, total, length, kind = struct.unpack_from("<4s4I", data)
    need((magic, version, total, kind) == (b"glTF", 2, len(data), 0x4e4f534a), "not a packed glTF 2 file")
    doc, start = json.loads(data[20:20 + length]), 28 + length

    def table(index):
        a = doc["accessors"][index]
        width = {"SCALAR": 1, "VEC3": 3, "VEC4": 4, "MAT4": 16}[a["type"]]
        view = doc["bufferViews"][a["bufferView"]]
        at = start + view.get("byteOffset", 0) + a.get("byteOffset", 0)
        return np.frombuffer(data, KIND[a["componentType"]], a["count"] * width, at).reshape(-1, width)

    def own(node):
        m = np.eye(4)
        m[:3, :3], m[:3, 3] = turn(node.get("rotation", [0, 0, 0, 1])), node.get("translation", [0, 0, 0])
        return m

    skin, *between = doc["skins"]
    world, queue = {}, [(skin["skeleton"], np.eye(4))]
    while queue:
        i, parent = queue.pop()
        world[i] = parent @ own(doc["nodes"][i])
        queue += [(j, world[i]) for j in doc["nodes"][i].get("children", [])]
    inverse = table(skin["inverseBindMatrices"]).reshape(-1, 4, 4).transpose(0, 2, 1)
    palette = [world[j] @ inverse[k] for k, j in enumerate(skin["joints"])]
    bones = {}
    for node in doc["nodes"]:
        extras = node.get("extras", {})
        if "mesh" not in node or extras.get("fittedEnvelope"):
            continue
        name, primitive = extras["id"], doc["meshes"][node["mesh"]]["primitives"][0]
        points = table(primitive["attributes"]["POSITION"]).astype(float)
        faces = table(primitive["indices"]).reshape(-1, 3).astype(int)
        need(name not in bones, f"{name} occurs twice")
        need(bool(HUNG.fullmatch(name)) == (node.get("skin", 0) > 0), f"{name} hangs in the wrong place")
        if node.get("skin", 0):
            pair = between[node["skin"] - 1]
            root = doc["nodes"][pair["skeleton"]]
            need(pair["name"] == name and root["children"] == pair["joints"] and len(pair["joints"]) == 2, f"{name} hangs badly")
            need("rotation" not in root and "translation" not in root and "inverseBindMatrices" not in pair, f"{name} is moved twice")
            joints, weights = (table(primitive["attributes"][k]) for k in ("JOINTS_0", "WEIGHTS_0"))
            expected = np.zeros_like(joints)
            expected[:, 1] = weights[:, 1] > 0
            need(np.array_equal(joints, expected) and (weights >= 0).all() and (weights[:, 2:] == 0).all()
                 and abs(weights.sum(1) - 1).max() < 1e-6, f"{name} has other weights")
            ends = [points @ m[:3, :3].T + m[:3, 3] for m in (own(doc["nodes"][j]) for j in pair["joints"])]
            bones[name] = (1000 * (weights[:, :1] * ends[0] + weights[:, 1:2] * ends[1]), faces)
            continue
        if "skin" in node:
            need(not FREE.fullmatch(name), f"{name} hangs on a joint of the rig")
            joints, weights = (table(primitive["attributes"][k]) for k in ("JOINTS_0", "WEIGHTS_0"))
            need((weights[:, 0] == 1).all() and (joints[:, 0] == joints[0, 0]).all(), f"{name} bends")
            m = palette[joints[0, 0]]
        else:
            need(FREE.fullmatch(name), f"{name} has no joint")
            m = own(node)
        bones[name] = (1000 * (points @ m[:3, :3].T + m[:3, 3]), faces)
    return bones, hashlib.sha256(data).hexdigest()


def volume(points, faces):
    a, b, c = points[faces].transpose(1, 0, 2)
    return np.einsum("ij,ij->i", a, np.cross(b, c)).sum() / 6


def inside(q, points, faces):
    """Which of the points q the closed surface goes around, by the solid angle of its triangles."""
    out = np.zeros(len(q), bool)
    for k in range(0, len(q), 64):
        a, b, c = (points[faces[:, i]][None] - q[k:k + 64, None] for i in range(3))
        x, y, z = (np.linalg.norm(v, axis=2) for v in (a, b, c))
        flat = x*y*z + (a*b).sum(2)*z + (b*c).sum(2)*x + (c*a).sum(2)*y
        out[k:k + 64] = np.arctan2((a * np.cross(b, c)).sum(2), flat).sum(1) > np.pi
    return out


def distance(q, points, faces):
    """Distance of each point to the nearest triangle."""
    a, b, c = (points[faces[:, i]] for i in range(3))
    n = np.cross(b - a, c - a)
    n /= np.linalg.norm(n, axis=1, keepdims=True) + 1e-12
    out = np.empty(len(q))
    for k, p in enumerate(q):
        height = ((p - a) * n).sum(1)
        foot, over = p - height[:, None] * n, np.ones(len(a), bool)
        edge = np.full(len(a), np.inf)
        for u, v in ((a, b), (b, c), (c, a)):
            over &= (np.cross(v - u, foot - u) * n).sum(1) >= 0
            t = np.clip(((p - u) * (v - u)).sum(1) / (((v - u) ** 2).sum(1) + 1e-12), 0, 1)
            edge = np.minimum(edge, np.linalg.norm(u + t[:, None] * (v - u) - p, axis=1))
        out[k] = np.where(over, np.abs(height), edge).min()
    return out


def near(p, f, lo, hi):
    """The triangles of a bone that reach into a box."""
    t = p[f]
    return f[((t.max(1) > lo) & (t.min(1) < hi)).all(1)]


def gap(one, two):
    """Smallest distance between two bones in mm, or minus the greatest depth of a point in the other.

    Surfaces that cross do so where both boxes overlap, so only that part counts. Beyond REACH_MM
    the answer is REACH_MM.
    """
    lo = np.maximum(one[0].min(0), two[0].min(0)) - REACH_MM
    hi = np.minimum(one[0].max(0), two[0].max(0)) + REACH_MM
    best, deep = REACH_MM, 0.
    for (p, _), (q, f) in ((one, two), (two, one)):
        faces = near(q, f, lo, hi)
        p = p[((p > lo) & (p < hi)).all(1)]
        if not len(p) or not len(faces):
            continue
        a, b, c = q[faces].transpose(1, 0, 2)
        middle, normal = (a + b + c) / 3, np.cross(b - a, c - a)
        at = np.concatenate([((x**2).sum(1)[:, None] + (middle**2).sum(1) - 2 * x @ middle.T).argmin(1)[None].T
                             for x in np.array_split(p, len(p) // 500 + 1)])[:, 0]
        away = p - middle[at]
        far = np.linalg.norm(away, axis=1)
        # A point behind its nearest triangle may be inside. The solid angle decides.
        behind = np.flatnonzero((away * normal[at]).sum(1) < 0)
        behind = behind[np.argsort(far[behind])]
        for k in np.array_split(behind, len(behind) // 40 + 1):
            if len(k) and (within := inside(p[k], q, f)).any():
                deep = max(deep, distance(p[k][within], q, faces).max())
        best = min(best, distance(p[np.argsort(far)[:30]], q, faces).min())
    return -deep if deep else float(best)


def check(bones, crossing=False):
    wanted = {f"{name}_{s}" for name in ARM + HAND + SMALL for s in "LR"}
    need(len(HAND) == 27, "a hand has 27 bones")
    need(set(bones) == wanted, f"missing or foreign: {sorted(set(bones) ^ wanted)[:4]}")
    for name, (points, faces) in bones.items():
        edges = np.concatenate([faces[:, [0, 1]], faces[:, [1, 2]], faces[:, [2, 0]]])
        key = edges[:, 0] * len(points) + edges[:, 1]
        back = edges[:, 1] * len(points) + edges[:, 0]
        need(len(np.unique(key)) == len(key) and np.array_equal(np.sort(key), np.sort(back)), f"{name} is open")
        need(volume(points, faces) > 0, f"{name} is inside out")
    worst, touch, tested = (np.inf, None), {}, 0
    gaps = {}
    for side in "LR":
        parts = {k[:-2]: v for k, v in bones.items() if k.endswith(side)}
        size = [volume(*bones[f"{k}_{s}"]) for k in ARM for s in (side, "LR".replace(side, ""))]
        need(all(abs(a / b - 1) < .03 for a, b in zip(size[::2], size[1::2])), f"arm {side} differs from the other")
        # The hollow of the blade faces the chest and its spine the back, so a left blade fits only the left.
        names = sorted(parts)
        boxes = {k: (v[0].min(0) - 2, v[0].max(0) + 2) for k, v in parts.items()}
        for i, a in enumerate(names):
            for b in names[i + 1:]:
                (la, ha), (lb, hb) = boxes[a], boxes[b]
                if (np.maximum(la, lb) > np.minimum(ha, hb)).any():
                    continue
                gaps[a, b] = gaps[b, a] = d = gap(parts[a], parts[b])
                tested += 1
                worst = min(worst, (float(d), f"{a}_{side} {b}_{side}"))
        # Both forearm bones stay on the humerus and beside each other at both ends.
        (u, uf), (r, _) = parts["ULNA"], parts["RADIUS"]
        down = r[np.linalg.norm(r - parts["HUMERUS"][0].mean(0), axis=1).argmax()] - r.mean(0)
        at = r @ (down / np.linalg.norm(down))
        for end, part in (("elbow", r[at < at.min() + 25]), ("wrist", r[at > at.max() - 25])):
            touch[f"radius {side} beside the ulna at the {end}"] = float(distance(part[::3], u, near(
                u, uf, part.min(0) - REACH_MM, part.max(0) + REACH_MM)).min())
        for a, b in (("ULNA", "HUMERUS"), ("RADIUS", "HUMERUS"), ("CLAVICLE", "SCAPULA"), ("HUMERUS", "SCAPULA"),
                     ("LUNATE", "RADIUS")):
            touch[f"{a}_{side} on {b}_{side}"] = gaps.get((a, b), np.inf)
    need(crossing or worst[0] > -CROSS_MM, f"{worst[1]} cross by {-worst[0]:.2f} mm")
    loose = max(touch, key=touch.get)
    need(touch[loose] < TOUCH_MM, f"{loose}: {touch[loose]:.2f} mm apart")
    return {"ulna_humerus_mm": {s: float(touch[f"ULNA_{s} on HUMERUS_{s}"]) for s in "LR"},
            "pairs": tested, "closest_mm": round(worst[0], 2), "closest": worst[1],
            "loosest_mm": round(float(touch[loose]), 2), "loosest": loose}


def faults(bones):
    """One good export with one thing wrong at a time."""
    def swap(**new):
        return {**bones, **new}
    p, f = bones["SCAPULA_L"]
    yield "a left blade on the right", swap(SCAPULA_R=(p + bones["SCAPULA_R"][0].mean(0) - p.mean(0), f))
    yield "a missing bone", {k: v for k, v in bones.items() if k != "LUNATE_L"}
    yield "a hole", swap(HAMATE_R=(bones["HAMATE_R"][0], bones["HAMATE_R"][1][1:]))
    yield "a bone turned inside out", swap(ULNA_L=(bones["ULNA_L"][0], bones["ULNA_L"][1][:, ::-1]))
    r = bones["RADIUS_L"][0]
    yield "a radius 6 mm off its seat", swap(RADIUS_L=(r + [0, -6, 0], bones["RADIUS_L"][1]))
    axis = r.mean(0) - bones["ULNA_L"][0].mean(0)
    yield "a radius pushed into the ulna", swap(RADIUS_L=(r - .5 * axis, bones["RADIUS_L"][1]))


def coverage(cover, bones, digest, status):
    """Compare every ray count to the geometry reread by this process."""
    need(cover["sha256"] == digest, "rays from a different file")
    records = cover["records"]
    need(cover["count"] == len(records) == len(bones) > 0, "missing bone measurements")
    measured = {r["name"].split(" · ", 1)[0]: r["tested"] for r in records}
    need(measured == {k: len(p) for k, (p, _) in bones.items()}, "wrong number of rays per bone")
    for key in ("tested", "outside", "ambiguous", "overlapped"):
        need(all(type(r[key]) is int and 0 <= r[key] <= r["tested"] for r in records)
             and cover[key] == sum(r[key] for r in records), f"inconsistent {key} count")
    need(all(r["overlapped"] <= r["ambiguous"] and r["ambiguous"] + r["outside"] <= r["tested"]
             for r in records), "inconsistent ray classification")
    need(status == int(bool(cover["outside"] or cover["ambiguous"])), "unexpected ray checker exit")


def elbow_stops(inspection):
    """Read both hinge sections. Check reported angles against the sector sum."""
    limits = inspection["fit"]["elbow_limits"]
    if [item["side"] for item in limits] != ["left", "right"]:
        raise ValueError("missing or transposed elbow limits")
    stops = {}
    for item in limits:
        first, last = item["uncompressed"], item["compression_end"]
        for section in (first, last):
            upper, fore = section["upper_deg"], section["forearm_deg"]
            if not (0 < upper < 90 and 0 < fore < 90 and
                    abs(section["contact_deg"] - (180 - upper - fore)) < 1e-9):
                raise ValueError("inconsistent elbow section")
        if not (0 < first["radius_m"] < last["radius_m"] and
                abs(first["radius_m"] * 155 - last["radius_m"] * 145) < 1e-10):
            raise ValueError("wrong elbow section radii")
        end = min(145., last["contact_deg"])
        if not (0 < item["max_deg"] <= end and end - item["max_deg"] < 0.1):
            raise ValueError("wrong elbow stop")
        stops[item["side"]] = item["max_deg"]
    return stops


def inspect_elbows(exe, person):
    cmd = [str(exe), "inspect", person, "--json"]
    run = subprocess.run(cmd, capture_output=True, timeout=120)
    if run.returncode:
        raise ValueError(f"inspect failed ({run.returncode}) {run.stderr[:300]}")
    report = json.loads(run.stdout)["data"]
    return dict(argv=cmd, exit=run.returncode, person_id=report["person"]["id"],
                stops_deg=elbow_stops(report), fit={k: report["fit"][k] for k in
                ("elbow_limits", "model", "basis_sha256")})


def part(exe, folder, who, pose, stops):
    out = folder / f"{who}-{pose}.glb"
    preset, *angles = ELBOWS[pose] if pose in ELBOWS else POSES[pose]
    angles = [a.replace("=stop", f"={stops[a.split('.')[0]]}") if a.endswith("=stop") else a
              for a in angles]
    select = [w for k in ("SHOULDER", "UPPER_ARM", "FOREARM", "WRIST", "HAND") for w in ("--search", k)]
    row = {"person": who, "pose": pose, "preset": preset, "request": PEOPLE[who],
           "angles_deg": {k: float(v) for k, v in (s.split("=") for s in angles)}}
    export = [str(exe), "anatomy", PEOPLE[who], "--layer", "bone", *select, "--overlay", "--preset", preset,
              *(w for a in angles for w in ("--set", a)), "-o", str(out), "--json"]
    inspect = ["node", str(Path(__file__).with_name("check_registration.mjs")), "--arms", str(out)]
    row.update(export=export, inspect=inspect)
    try:
        run = subprocess.run(export, capture_output=True, text=True, timeout=300)
        row["export_exit"] = run.returncode
        need(not run.returncode, "export failed: " + (run.stderr or run.stdout)[:300])
        skin = subprocess.run(inspect, capture_output=True, text=True, timeout=300)
        row["inspect_exit"] = skin.returncode
        need(skin.stdout, "no answer about the skin: " + skin.stderr[:300])
        cover = json.loads(skin.stdout)
        bones, row["sha256"] = read(out)
        coverage(cover, bones, row["sha256"], skin.returncode)
        row["undecided"] = cover["ambiguous"] - cover["overlapped"]
        row.update({k: cover[k] for k in ("tested", "outside", "overlapped", "atlas_sha256")})
        listed = [t for t, known in (("skin", SKIN_FAULT.get(pose)), ("cross", CROSS_FAULT.get((who, pose)))) if known]
        row |= check(bones, "cross" in listed)
        found = [t for t, wrong in (("skin", cover["outside"] + cover["overlapped"] > 0), ("cross", row["closest_mm"] <= -CROSS_MM)) if wrong]
        need("skin" not in found or "skin" in listed, f"{cover['outside']} points outside the skin and "
             f"{cover['overlapped']} where it overlaps itself, most of {cover['records'][0]['name']}")
        undecided = cover["ambiguous"] - cover["overlapped"]
        need(undecided <= UNDECIDED * cover["tested"], f"rays through the skin disagree about {undecided} points")
    except (Fault, OSError, subprocess.TimeoutExpired, ValueError, IndexError, KeyError, TypeError, struct.error) as fault:
        return {**row, "ok": False, "fault": str(fault)}
    return {**row, "ok": True, "known": found}


def refuse(path):
    """Names of the damaged copies that were accepted, and the number tried."""
    bones, _ = read(path)
    check(bones)
    accepted, tried = [], 0
    for name, bad in faults(bones):
        tried += 1
        try:
            check(bad)
        except Fault:
            continue
        accepted.append(name)
    return accepted, tried


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("people", type=Path)
    parser.add_argument("folder", type=Path)
    parser.add_argument("--jobs", type=int, default=8)
    parser.add_argument("--elbows", action="store_true", help="five bends with the palms up and down")
    args = parser.parse_args()
    exe = args.people.resolve(strict=True)
    args.folder.mkdir(parents=True)
    poses = ELBOWS if args.elbows else POSES
    fits = {name: inspect_elbows(exe, person) for name, person in PEOPLE.items()}
    work = [(who, pose, fits[who]["stops_deg"]) for who in PEOPLE for pose in poses]
    rows = []
    with ProcessPoolExecutor(args.jobs) as pool:
        for job in [pool.submit(part, exe, args.folder, *w) for w in work]:
            rows.append(job.result())
            print(json.dumps(rows[-1]), flush=True)
    summary = {"reader_sha256": hashlib.sha256(Path(__file__).read_bytes()).hexdigest(),
               "files": len(rows), "passed": sum(r["ok"] for r in rows), "cross_mm": CROSS_MM, "touch_mm": TOUCH_MM,
               "program_sha256": hashlib.sha256(exe.read_bytes()).hexdigest()}
    good = next((r for r in rows if r["ok"] and not r["known"]), None)
    if good:
        accepted, tried = refuse(args.folder / f"{good['person']}-{good['pose']}.glb")
        summary |= {"damaged": tried, "damage_accepted": accepted}
    known = {}
    for r in rows:
        for kind in r.get("known", []):
            item = SKIN_FAULT[r["pose"]] if kind == "skin" else CROSS_FAULT[r["person"], r["pose"]]
            known.setdefault(item, []).append(f"{r['person']}-{r['pose']} {kind}")
    seen = {r["pose"] for r in rows if "skin" in r.get("known", [])}
    seen |= {(r["person"], r["pose"]) for r in rows if "cross" in r.get("known", [])}
    listed = [] if args.elbows else [*SKIN_FAULT, *CROSS_FAULT]
    summary |= {"known_faults": known, "clean": sum(r["ok"] and not r["known"] for r in rows),
                "repaired_but_listed": [str(k) for k in listed if k not in seen]}
    summary["ok"] = (bool(good) and summary["passed"] == len(work) and not summary["damage_accepted"]
                     and not summary["repaired_but_listed"])
    print(json.dumps(summary))
    with (args.folder / "arms.json").open("x") as log:
        json.dump({"summary": summary, "fits": fits, "rows": rows}, log, indent=1)
    raise SystemExit(not summary["ok"])


if __name__ == "__main__":
    main()
