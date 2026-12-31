"""Measure the delivered elbows at rest, in motion and with their corrections removed.

Run 'export' where the release CLI lives, then 'read' with Blender. The two
steps may be on different machines. Copy the whole export directory. The
reader uses the poses, animation, joint transforms and actual skin weights.
It does not call back into the fitter.

python3 scripts/check_elbows.py export OUT --people PATH/people --jobs 3
python3 scripts/check_elbows.py read OUT MEASUREMENTS --blender PATH/blender --jobs 2
Add --adults on both invocations for 20 adults in steps of five degrees.
"""
import argparse
from concurrent.futures import ThreadPoolExecutor
from hashlib import sha256
import json
from pathlib import Path
import subprocess
import sys

import numpy as np

HERE = Path(__file__).resolve()
sys.path.insert(0, str(HERE.parent))
from check_arms import PEOPLE, elbow_stops, inspect_elbows
from check_motion_surface import Export, intersections, volume


ADULTS = {
    "w47": "23y woman 158cm 47kg", "w52": "31y woman 170cm 52kg",
    "w60": "26y woman 165cm 60kg", "w67": "45y woman 155cm 67kg",
    "w74": "32y woman 170cm 74kg", "w81": "55y woman 163cm 81kg",
    "w88": "45y woman 175cm 88kg", "w94": "28y woman 166cm 94kg",
    "w105": "45y woman 170cm 105kg", "w114": "29y woman 178cm 114kg",
    "m56": "28y man 169cm 56kg", "m64": "42y man 181cm 64kg",
    "m78": "28y man 180cm 78kg", "m85": "51y man 189cm 85kg",
    "m92": "36y man 170cm 92kg", "m100": "40y man 180cm 100kg",
    "m110": "45y man 185cm 110kg", "m118": "45y man 176cm 118kg",
    "m130": "28y man 178cm 130kg", "m135": "39y man 190cm 135kg",
}
FPS = 8
LIMIT = 0.05
LINK = 0.3196  # Reference upper arm, metres
NEAR = 0.005   # Distance for reporting proximity, not an anatomical limit


def sequence(adults, stops):
    # Include every five-degree mark and each joint's exact final angle.
    # If the arms differ, leave the shorter sweep at its own limit.
    if adults:
        bends = [a for a in range(0, 145, 5) if a < max(stops.values())]
    else:
        bends = [0, 45, 90, 120]
    bends.append("stop")
    if adults:
        turns = [(bends, 0, 0), (bends[::-1], -75, 80), (bends, 80, -75)]
    else:
        turns = [([0], 0, 0), (bends, -75, 80), (["stop"], 0, 0), (bends[::-1], 80, -75), ([0], 0, 0)]
    keys = []
    for arc, left, right in turns:
        for angle in arc:
            pose = {}
            for side, turn in (("left", left), ("right", right)):
                limit = stops[side]
                pose[side+".abduct"] = 15
                pose[side+".elbow"] = limit if angle == "stop" else min(angle, limit)
                pose[side+".pronate"] = turn
            keys.append(dict(time_s=len(keys) / (FPS if adults else 2),
                             pose=dict(support="free", angles_deg=pose)))
    return dict(easing="linear", keys=keys)


def control(pose, stops):
    return all(pose[side+".elbow"] in (0, 90, stop) for side, stop in stops.items())


def require(ok, why):
    if not ok:
        raise ValueError(why)


def unit(v):
    return v / np.linalg.norm(v)


def rings(enter, leave):
    """Recover polygons by original edge IDs. A patch boundary can leave an open arc."""
    links = {tuple(pair): k for k, pair in enumerate(enter)}
    require(len(links) == len(enter) == len(set(map(tuple, leave))), "branched cut")
    unseen = set(range(len(enter)))
    while unseen:
        i = next(iter(unseen))
        ring = []
        while i in unseen:
            unseen.remove(i)
            ring.append(i)
            i = links.get(tuple(leave[i]))
        if i == ring[0]:
            yield ring


def half_section(a, b, centre, way, divide):
    """Clip an oriented loop against the crease and close it along the cut."""
    u, v = (a + centre) @ divide, (b + centre) @ divide
    positive, following = u >= 0, v >= 0
    crosses = positive != following
    if crosses.any():
        split = a[crosses] + (b[crosses] - a[crosses]) * (u[crosses] / (u - v)[crosses])[:, None]
        a, b = a.copy(), b.copy()
        a[crosses & following] = split[following[crosses]]
        b[crosses & positive] = split[positive[crosses]]
        # Follow the clipping line between exit and entry. There
        # may be more than one strip, for example near the point.
        line = np.cross(divide, way)
        stops, starts = split[positive[crosses]], split[following[crosses]]
        keep = positive | following
        a = np.vstack((a[keep], stops[np.argsort(stops @ line)]))
        b = np.vstack((b[keep], starts[np.argsort(starts @ line)]))
    elif not positive.any():
        return 0, 0.
    area = np.cross(a, b) @ way
    turns = np.arctan2(area, (a * b).sum(axis=1)).sum() / (2 * np.pi)
    return round(abs(float(turns)), 5), abs(float(area.sum())) / 2


def section(p, faces, centre, way, divide):
    """Area in m² of the unique closed contour enclosing this bone axis.

    p and centre are relative to the elbow. Each arm can cut the same
    plane twice at a deep bend. Identify the loop before cutting it, so
    an unrelated open strip cannot be mistaken for a full section.
    """
    q = p - centre
    d = q @ way
    above = d > 0
    chosen = above[faces]
    f = faces[chosen.any(axis=1) & ~chosen.all(axis=1)]
    other = np.roll(f, -1, axis=1)
    cut = above[f] != above[other]
    i, j = f[cut], other[cut]
    points = q[i] + (q[j] - q[i]) * (d[i] / (d[i] - d[j]))[:, None]
    edges = np.sort(np.stack((i, j), axis=1), axis=1)
    a, b = points[above[i]], points[~above[i]]
    areas = []
    for loop in rings(edges[above[i]], edges[~above[i]]):
        turns, area = half_section(a[loop], b[loop], centre, way, divide)
        if turns == 1 and area > 0:
            areas.append(area)
    return areas[0] if len(areas) == 1 else None


def proximity(p, upper, fore):
    """Area of upper-arm triangles with centres within 5 mm of the forearm.

    This is a surface proximity measurement. It estimates neither the
    pressure nor the area carrying a load. Exclude the shared crease.
    """
    from mathutils.bvhtree import BVHTree
    q = p[fore]
    a, b, c = p[upper].transpose(1, 0, 2)
    middle = (a + b + c) / 3
    lo, hi = q.min(axis=(0, 1)) - NEAR, q.max(axis=(0, 1)) + NEAR
    possible = np.flatnonzero(((lo <= middle) & (middle <= hi)).all(axis=1))
    if not len(possible):
        return 0.
    tree = BVHTree.FromPolygons(p.tolist(), fore, all_triangles=True)
    ids = [k for k in possible if tree.find_nearest(middle[k], NEAR)[0] is not None]
    return float(np.linalg.norm(np.cross(b[ids] - a[ids], c[ids] - a[ids]), axis=1).sum()) / 2


def turns(first, second, axis, side):
    """The distal forearm joint carries half the turn, with no bend.

    In the proximal rotation, strip off that same half to get the
    hinge. At equal bends it must agree across all turns of the palm.
    Comparisons use the rotation, independent of quaternion sign.
    """
    require(first.shape == second.shape and first.ndim == 2 and first.shape[1] == 4,
            "missing forearm rotations")
    for rotation in (first, second):
        require(np.all(np.abs(np.linalg.norm(rotation, axis=1) - 1) < 1e-5), "invalid rotation")
    u, w = first[:, :3], first[:, 3:]
    v, z = second[:, :3], second[:, 3:]
    along = (v @ axis)[:, None]
    require(np.max(np.linalg.norm(v - along * axis, axis=1)) < 1e-5, "off-axis turn")
    sign = 1 if side == "left" else -1
    angle = sign * 4 * np.degrees(np.arctan2(along * np.sign(z), np.abs(z)))
    # first times the inverse of second, in glTF x,y,z,w order.
    hinge = np.column_stack((u * z - w * v - np.cross(u, v), w * z + (u * v).sum(1)[:, None]))
    return angle[:, 0], hinge


def confirm_turns(angle, hinge, side, at):
    reference = {}
    for i, pose in at.items():
        expected = pose[side + ".pronate"]
        require(abs(angle[i] - expected) < 0.1, f"{side} turn {angle[i]}, requested {expected}")
        base = reference.setdefault(pose[side + ".elbow"], hinge[i])
        require(abs(base @ hinge[i]) > 1 - 1e-6, f"{side} unequal turns of the forearm")


def weight_range(channels):
    low, high = np.inf, -np.inf
    moves = False
    for (_, kind), values in channels.items():
        if kind == "weights":
            require(values.ndim == 2 and values.size and ((values >= 0) & (values <= 1)).all(),
                    "invalid correction weight")
            moves |= bool(np.any(values != values[0]))
            low, high = min(low, float(values.min())), max(high, float(values.max()))
    require(moves, "missing animated corrections")
    return [low, high]


class Arm:
    def __init__(self, model, first, name, at):
        self.side = name
        suffix = "." + name[0].upper()
        names = [n["name"] for n in model.nodes[:len(first)]]
        self.joint = j = names.index("upperarm01" + suffix)
        require([names[j+2], names[j+4]] == ["lowerarm01" + suffix, "wrist" + suffix], "arm joints")
        self.turn, hinge = turns(model.channels[j+2, "rotation"], model.channels[j+3, "rotation"],
                                 unit(first[j+4] - first[j+2]), name)
        confirm_turns(self.turn, hinge, name, at)
        self.size = np.linalg.norm(first[j] - first[j+2]) / LINK
        offset = model.vertices - first[j+2]
        near = np.linalg.norm(offset, axis=1) < 0.24 * self.size
        self.faces = f = model.faces[near[model.faces].all(axis=1)]
        along = (offset @ unit(first[j] - first[j+2])) / self.size
        self.upper = f[(along[f] > 0.02).all(axis=1)]
        self.fore = f[(along[f] < -0.02).all(axis=1)]
        require(len(self.upper) and len(self.fore), "empty elbow patch")

    def sample(self, posed, heads, requested, frame):
        j = self.joint
        elbow = heads[j+2]
        p = posed - elbow
        up, fore = [unit(heads[k] - elbow) for k in (j, j+4)]
        bend = float(np.degrees(np.arccos(np.clip(-(up @ fore), -1, 1))))
        hits = intersections(p, self.faces)
        row = dict(side=self.side, actual_deg=bend, actual_turn_deg=float(self.turn[frame]),
                   intersections=len(hits),
                   sample_pairs=hits[:3], near_m2=proximity(p, self.upper, self.fore),
                   # Close the fixed patch to the hinge, as in the
                   # native volume test. This is a signed cone integral.
                   cone_m3=volume(p, self.faces))
        if requested is None:
            return row
        expected = requested[self.side+".elbow"]
        require(abs(bend - expected) < 0.1, f"delivered angle {bend}, requested {expected}")
        row.update(bend_deg=expected, turn_deg=requested[self.side+".pronate"])
        row["area_m2"] = {
            part + "_" + cut: section(p, self.faces, 0.06 * scale * way, way, divide)
            for part, way, divide in (("upper", up, up-fore), ("fore", fore, fore-up))
            for cut, scale in (("fixed", 1.), ("scaled", self.size))
        }
        return row


def patch(model, first):
    # Near the armpit, a sphere around the bind elbow reaches the
    # chest and even the pelvis. Restrict the integral and proximity
    # checks to skin carried mainly by the arm. Select in the bind pose
    # once so the volume uses the same material triangles at every bend.
    near = np.zeros(len(model.vertices), bool)
    names = [n["name"] for n in model.nodes[:len(first)]]
    for side in ("L", "R"):
        j = names.index("upperarm01." + side)
        size = np.linalg.norm(first[j] - first[j+2]) / LINK
        belongs = (model.indices >= j) & (model.indices <= j+4)
        weight = (belongs * model.weights).sum(axis=1)
        within = np.linalg.norm(model.vertices - first[j+2], axis=1) < 0.24 * size
        near |= within & (weight > 0.5)
    ids, mapping = np.unique(model.faces[near[model.faces].all(axis=1)], return_inverse=True)
    model.faces = mapping.reshape(-1, 3)
    model.vertices = model.vertices[ids]
    model.indices = model.indices[ids]
    model.weights = model.weights[ids]
    model.targets = [a[ids] for a in model.targets]


def compare(rows):
    straight = {(r["side"], r["turn_deg"]): r for r in rows if r.get("bend_deg") == 0}
    for r in rows:
        failed = []
        if r["intersections"]:
            failed.append("skin crossing")
        if "area_m2" in r:
            same = straight[r["side"], r["turn_deg"]]
            neutral = straight[r["side"], 0]
            r["cone_change"] = r["cone_m3"] / same["cone_m3"] - 1
            for tag, base in (("same_turn", same), ("neutral", neutral)):
                change = r[tag] = {}
                for plane, area in r["area_m2"].items():
                    full = base["area_m2"][plane]
                    require(full and full > 0., "open straight section")
                    diff = change[plane] = None if area is None else area / full - 1
                    if diff is None or abs(diff) > LIMIT:
                        failed.append(f"{plane} {tag}")
        r["failures"] = failed
    return sum(bool(r["failures"]) for r in rows)


def refuse_past_stop(program, person, path, stops):
    rows = []
    for side, stop in stops.items():
        output = path.with_name(f"{path.stem}-{side}-refused.glb")
        angle = round(stop + 1, 1)
        cmd = [program, "pose", person, "--set", f"{side}.elbow={angle}", "-o", str(output), "--json"]
        run = subprocess.run(cmd, capture_output=True, timeout=120)
        row = dict(argv=cmd, exit=run.returncode, angle_deg=angle, side=side, wrote=output.exists(),
                   stdout=run.stdout.decode(), stderr=run.stderr.decode())
        rows.append(row)
    return rows


def checked_stops(meta, person):
    """Require both contact refusals and the inspection for this precise fit."""
    inspection = meta["inspection"]
    require(inspection["argv"][1:] == ["inspect", person, "--json"] and inspection["exit"] == 0,
            "missing inspection")
    stops = elbow_stops(inspection)
    require(stops == inspection["stops_deg"], "different stops")
    negatives = meta["refused"]
    require([r["side"] for r in negatives] == ["left", "right"], "missing refusals")
    for row in negatives:
        side = row["side"]
        angle = round(stops[side] + 1, 1)
        require(row["angle_deg"] == angle and row["argv"][1:5] ==
                ["pose", person, "--set", f"{side}.elbow={angle}"], "wrong negative pose")
        require(row["exit"] == 3 and not row["stdout"] and not row["wrote"], "accepted past contact")
        error = json.loads(row["stderr"])["error"]
        require(error["code"] == "joint_limit" and side + ".elbow" in error["message"]
                and "contact" in (error["message"] + error["hint"]), "missing contact reason")
    return stops


def check(path, adults):
    person = (ADULTS if adults else PEOPLE)[path.stem]
    meta = json.loads(path.with_suffix(".json").read_bytes())
    require(meta["exit"] == 0 and meta["argv"][1:3] == ["animate", person], "wrong export")
    stops = checked_stops(meta, person)
    clip = path.with_suffix(".poses.json").read_bytes()
    poses = sequence(adults, stops)
    require(json.loads(clip) == poses, "wrong poses")
    m = Export(path)
    digest = sha256(m.blob).hexdigest()
    require(digest == meta["report"]["data"]["artifact"]["sha256"], "different animation")
    keys = poses["keys"]
    at = {round(k["time_s"] * FPS): k["pose"]["angles_deg"] for k in keys}
    count = round(keys[-1]["time_s"] * FPS) + 1
    require(np.array_equal(m.times, np.arange(count) / FPS), "incomplete samples")
    first = np.linalg.inv(m.binds)[:, :3, 3]
    patch(m, first)
    strengths = weight_range(m.channels)
    arms = [Arm(m, first, side, at) for side in ("left", "right")]
    rows, plain = [], []
    for i in range(count):
        points, joints = m.skin(i, 0.)
        for arm in arms:
            rows.append(dict(frame=i, **arm.sample(points, joints, at.get(i), i)))
        require(all(r["cone_m3"] > 0 for r in rows[-2:]), "inverted arm patch")
    # Remove corrections only. Rigid motion, skin weights and all
    # joint transforms must remain exactly those of the failing pose.
    m.targets = [np.zeros_like(t) for t in m.targets]
    for i, pose in at.items():
        if not control(pose, stops):
            continue
        points, joints = m.skin(i, 0.)
        for arm in arms:
            plain.append(dict(frame=i, **arm.sample(points, joints, pose, i)))
    failures = compare(rows)
    disabled = compare(plain)
    return dict(person=person, file=path.name, sha256=digest, argv=meta["argv"],
                inspection=meta["inspection"], refused=meta["refused"],
                program_sha256=meta.get("program_sha256"),
                clip_sha256=sha256(clip).hexdigest(), reader=sha256(HERE.read_bytes()).hexdigest(),
                weight_range=strengths, keyed=2*len(at), rate_hz=FPS,
                samples=2*count, failures=failures, disabled_failures=disabled, near_m=NEAR,
                tolerance=LIMIT, rows=rows, disabled=plain, passed=failures == 0 and disabled > 0)


def write(path, data):
    with path.open("x") as f:
        json.dump(data, f, allow_nan=False, separators=(",", ":"))
        f.write("\n")


def validate(data, person, path, adults):
    """Require a complete read of this specific export, even on a clean Blender exit."""
    require(data["person"] == person and data["sha256"] == sha256(path.read_bytes()).hexdigest(),
            "wrong file in measurements")
    require(data["reader"] == sha256(HERE.read_bytes()).hexdigest(), "wrong reader")
    meta = json.loads(path.with_suffix(".json").read_bytes())
    stops = checked_stops(meta, person)
    require(data["inspection"] == meta["inspection"] and data["refused"] == meta["refused"],
            "wrong contact evidence")
    keys = sequence(adults, stops)["keys"]
    count = round(keys[-1]["time_s"] * FPS) + 1
    samples = [(row["frame"], row["side"]) for row in data["rows"]]
    require(data["samples"] == len(samples) == 2 * count and
            samples == [(i, s) for i in range(count) for s in ("left", "right")], "incomplete measurements")
    controls = [round(k["time_s"] * FPS) for k in keys if control(k["pose"]["angles_deg"], stops)]
    require([(r["frame"], r["side"]) for r in data["disabled"]] ==
            [(i, s) for i in controls for s in ("left", "right")], "incomplete disabled measurements")
    for records, key in (("rows", "failures"), ("disabled", "disabled_failures")):
        require(data[key] == sum(bool(r["failures"]) for r in data[records]), "wrong failure count")
    require(data["passed"] is (data["failures"] == 0 and data["disabled_failures"] > 0), "wrong verdict")


def run(args):
    directory = args.directory.resolve()
    exporting = args.operation == "export"
    table = ADULTS if args.adults else PEOPLE
    if exporting:
        directory.mkdir(parents=True)
    program = str(args.people.resolve()) if exporting else str(args.blender)
    program_hash = sha256(Path(program).read_bytes()).hexdigest() if exporting else None
    output = directory if exporting else args.results.resolve()
    if not exporting:
        output.mkdir(parents=True)

    def one(name):
        path = directory / (name + ".glb")
        result = output / (name + ".json")
        if exporting:
            clip = path.with_suffix(".poses.json")
            cmd = [program, "animate", table[name], "--clip", str(clip),
                   "--fps", str(FPS), "-o", str(path), "--json"]
        else:
            cmd = [program, "-b", "-noaudio", "--factory-startup", "--disable-autoexec",
                   "-t", "1", "--python-exit-code", "1", "-P", str(HERE), "--",
                   str(path), str(result), *(["--adults"] if args.adults else [])]
        row = dict(person=name, argv=cmd, passed=False, exit=None)
        try:
            if exporting:
                inspection = inspect_elbows(program, table[name])
                stops = inspection["stops_deg"]
                row["stops_deg"] = stops
                write(clip, sequence(args.adults, stops))
                refused = refuse_past_stop(program, table[name], path, stops)
            r = subprocess.run(cmd, capture_output=True, timeout=600)
            row["exit"] = r.returncode
            with (output / (name + ".log")).open("xb") as log:
                log.write(r.stdout + r.stderr)
            if exporting:
                require(not r.returncode, "export failed")
                receipt = dict(argv=cmd, exit=r.returncode, program_sha256=program_hash,
                               report=json.loads(r.stdout), inspection=inspection, refused=refused)
                write(result, receipt)
                checked_stops(receipt, table[name])
                row["sha256"] = sha256(path.read_bytes()).hexdigest()
                require(row["sha256"] == receipt["report"]["data"]["artifact"]["sha256"], "export changed")
                row["passed"] = True
            else:
                require(not r.returncode, "reader failed")
                data = json.loads(result.read_bytes())
                validate(data, table[name], path, args.adults)
                row["stops_deg"] = data["inspection"]["stops_deg"]
                row.update({k: data[k] for k in ("samples", "failures", "disabled_failures", "passed", "sha256")})
        except (OSError, subprocess.TimeoutExpired, ValueError, KeyError, TypeError) as error:
            row["error"] = str(error)
        print(json.dumps(row, separators=(",", ":")), flush=True)
        return row

    with ThreadPoolExecutor(max_workers=args.jobs) as workers:
        rows = list(workers.map(one, table))
    passed = all(r["passed"] for r in rows) and len(rows) == len(table)
    write(output / (args.operation + ".json"), dict(passed=passed, argv=sys.argv, rows=rows,
          reader_sha256=sha256(HERE.read_bytes()).hexdigest(), subjects=len(table),
          fps=FPS, area_fraction_limit=LIMIT, sampling_radius_m=NEAR))
    return 0 if passed else 1


def main():
    require(__debug__, "run without -O so the GLB reader verifies its input")
    if "--" in sys.argv:  # One Blender process per fit
        path, result, *flags = sys.argv[sys.argv.index("--")+1:]
        write(Path(result), check(Path(path), "--adults" in flags))
        return 0
    parser = argparse.ArgumentParser(description=__doc__)
    commands = parser.add_subparsers(dest="operation", required=True)
    export = commands.add_parser("export")
    export.add_argument("--people", type=Path, required=True)
    read = commands.add_parser("read")
    read.add_argument("--blender", default="blender")
    for part in (export, read):
        part.add_argument("directory", type=Path)
        part.add_argument("--jobs", type=int, default=2)
        part.add_argument("--adults", action="store_true")
    read.add_argument("results", type=Path, help="new directory for the measurements")
    return run(parser.parse_args())


if __name__ == "__main__":
    status = main()
    if status:
        sys.exit(status)
