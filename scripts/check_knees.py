"""Export the 20 adult knee sweeps, then measure the actual skinned triangles in Blender.

python3 -B scripts/check_knees.py export FILES --people target/release/people
blender -b --factory-startup --disable-autoexec --python-exit-code 1 -P scripts/check_knees.py -- read FILES RESULTS

Keep the whole export directory when moving between machines. Both destinations
must be new. RESULTS holds both the delivered poses and the same animation with
just the six knee targets suppressed. The extra caps are measurement surfaces,
excluded from the intersection and orientation checks.
"""
import argparse
from concurrent.futures import ThreadPoolExecutor
from hmac import compare_digest
import json
from pathlib import Path
import subprocess
import sys

import numpy as np

HERE = Path(__file__).resolve()
sys.path.insert(0, str(HERE.parent))
from check_elbows import rings, section, unit, weight_range
from check_limits import ELBOW_ADULTS as ADULTS
from check_motion_surface import Export, intersections, volume
from study_command import digest
from study_files import matches, read as load_file

FPS = 8
END = 130
SIDES = ("left", "right")
CUTS = (.12, .18, .24, .30)  # distances along each link in units of bind thigh length
# The quaternions and target weights are stored in glTF float32 accessors.
DEG_TOLERANCE = .0001
WEIGHT_TOLERANCE = 1.e-6


def require(test, message):
    if not test:
        raise ValueError(message)


def poses():
    bends = sorted([*range(0, END + 1, 5), 116])
    pairs = [(angle, angle) for angle in bends]
    for angle in [112, 114, 115.99, 116, 116.01, 120, 125, 129, 129.99, END]:
        pairs += [(angle, 60), (60, angle)]
    return dict(easing="linear", keys=[dict(time_s=i / FPS, pose=dict(
        support="free", angles_deg={"left.knee": left, "right.knee": right}))
        for i, (left, right) in enumerate(pairs)])


def write(path, value):
    with path.open("x") as stream:
        json.dump(value, stream, allow_nan=False)
        stream.write("\n")


def response(raw, action):
    try:
        return json.loads(raw)
    except ValueError as error:
        raise ValueError(f"invalid JSON from people {action}") from error


def refuse(exe, person, path):
    for side in SIDES:
        output = path.with_name(f"{path.stem}-{side}-refused.glb")
        cmd = [exe, "pose", person, "--set", f"{side}.knee={END + 1}", "-o", str(output), "--json"]
        run = subprocess.run(cmd, capture_output=True, text=True, timeout=120)
        yield dict(argv=cmd, side=side, wrote=output.exists(), exit=run.returncode,
                   stdout=run.stdout, stderr=run.stderr)


def verify(report, path):
    person = ADULTS[path.stem]
    require(report["exit"] == 0 and report["argv"][1:3] == ["animate", person], "wrong person or export")
    cmd = report["argv"]
    require(len(cmd) == 10 and cmd[3] == "--clip" and Path(cmd[4]).name == path.with_suffix(".poses.json").name
            and cmd[5:8] == ["--fps", str(FPS), "-o"] and Path(cmd[8]).name == path.name and cmd[9] == "--json",
            "wrong export arguments")
    data = report["report"]["data"]
    require(data["artifact"]["published"] and matches(path, data["artifact"]["sha256"]), "changed artifact")
    clip = path.with_suffix(".poses.json")
    require(load_file(clip) == poses() and matches(clip, report["clip_sha256"]), "wrong sweep")
    require([row["side"] for row in report["refused"]] == list(SIDES), "missing limit control")
    for row in report["refused"]:
        site = row["side"] + ".knee"
        cmd = row["argv"]
        require(cmd[:4] == [report["argv"][0], "pose", person, "--set"] and
                cmd[4] == f"{site}={END + 1}", "wrong negative control")
        require(row["exit"] == 3 and not row["wrote"] and not row["stdout"], "did not refuse the pose")
        error = response(row["stderr"], "pose")["error"]
        require(error["code"] == "joint_limit" and site in error["message"], "wrong joint refusal")


def export(exe, folder, name, binary):
    person = ADULTS[name]
    path = folder / (name + ".glb")
    clip = path.with_suffix(".poses.json")
    write(clip, poses())
    cmd = [exe, "animate", person, "--clip", str(clip), "--fps", str(FPS), "-o", str(path), "--json"]
    row = dict(argv=cmd, program_sha256=binary, clip_sha256=digest(clip), refused=list(refuse(exe, person, path)))
    run = subprocess.run(cmd, capture_output=True, text=True, timeout=600)
    row.update(exit=run.returncode, report=response(run.stdout, "animate") if not run.returncode else None, stderr=run.stderr)
    write(path.with_suffix(".json"), row)
    verify(row, path)
    return dict(sha256=digest(path), keys=len(poses()["keys"]), exit=row["exit"])


def cap(faces, count):
    """Close the two ends of the same material patch on every frame."""
    edges = np.column_stack((faces.ravel(), np.roll(faces, -1, axis=1).ravel()))
    _, start, use = np.unique(np.sort(edges, axis=1), axis=0, return_index=True, return_counts=True)
    require(len(use) and use.max() <= 2 and len(np.unique(edges, axis=0)) == len(edges),
            "nonmanifold patch or inconsistent winding")
    cut = edges[start[use == 1]]
    loops = [cut[indices, 0] for indices in rings(cut[:, :1], cut[:, 1:])]
    require(len(loops) == 2 and sum(map(len, loops)) == len(cut), "expected thigh and calf boundaries")
    # Each new triangle traverses the original boundary in reverse.
    lids = [np.column_stack((np.roll(loop, -1), loop, np.full(len(loop), count+i)))
            for i, loop in enumerate(loops)]
    return np.vstack([faces, *lids]), loops


def reversed_faces(points, faces):
    """Compare each triangle to area-weighted normals on its own one-ring."""
    a, b, c = points[faces].transpose(1, 0, 2)
    normal = np.cross(b-a, c-a)
    require(np.isfinite(normal).all() and np.all(np.linalg.norm(normal, axis=1) > 0.), "collapsed knee triangle")
    field = np.zeros_like(points)
    for ids in faces.T:
        np.add.at(field, ids, normal)
    field /= np.maximum(np.linalg.norm(field, axis=1)[:, None], 1.e-21)
    return np.flatnonzero(np.sum(field[faces].sum(axis=1) * normal, axis=1) <= 0.)


def read_angles(rotations, demand):
    """A single flexion input turns about local X. Accept either sign of q."""
    require(rotations.shape == (len(demand), 4), "missing knee turns")
    length = np.linalg.norm(rotations, axis=1)
    require(np.all(np.abs(length-1.) < 1.e-6) and np.all(rotations[:, 1:3] == 0.), "wrong hinge")
    same = rotations * np.sign(rotations[:, 3:4])
    angles = np.degrees(2 * np.arctan2(same[:, 0], same[:, 3]))
    require(np.all(np.abs(angles-demand) < DEG_TOLERANCE), "wrong bend")
    return angles


def check_weights(names, tracks, side, angles):
    """Reconstruct the primary and residual weights from the recorded turn."""
    s = np.sin(np.radians(angles) / 2)
    a, b, c = np.sin(np.radians([60., 116., END]) / 2)
    expected = [s, np.clip((s-a)/(b-a), 0., 1.), np.clip((s-b)/(c-b), 0., 1.)]
    channels = []
    for field, target in zip(("Knee", "Fold", "Deep"), expected, strict=True):
        key = field + "." + side[0].upper()
        require(names.count(key) == 1, f"missing or duplicate {key}")
        column = names.index(key)
        require(tracks.shape == (len(angles), len(names)) and
                np.all(np.abs(tracks[:, column]-target) < WEIGHT_TOLERANCE), f"wrong track {key}")
        channels.append(column)
    return channels


class Knee:
    """Hold the same triangles throughout the sweep and the control."""

    def __init__(self, model, side, first, keys, names, tracks):
        self.side = side
        suffix = "." + side[0].upper()
        joints = [node["name"] for node in model.nodes[:len(first)]]
        j = joints.index("upperleg01" + suffix)
        self.hip, self.knee, self.foot = j, j+2, j+4
        require([joints[self.knee], joints[self.foot]] == ["lowerleg01" + suffix, "foot" + suffix],
                "wrong leg order")
        self.demand = [k["pose"]["angles_deg"][side + ".knee"] for k in keys]
        self.angles = read_angles(model.channels[self.knee, "rotation"], self.demand)
        self.columns = check_weights(names, tracks, side, self.angles)

        self.size = np.linalg.norm(first[j] - first[self.knee])
        # The sphere stays in bind space. Exclude the opposite leg in a narrow stance.
        within = np.linalg.norm(model.vertices-first[self.knee], axis=1) < .56 * self.size
        chain = (model.indices >= j) & (model.indices <= self.foot)
        self.mask = within & ((model.weights * chain).sum(axis=1) > .5)
        self.lookup = np.flatnonzero(self.mask[model.faces].all(axis=1))
        require(len(self.lookup), "empty knee patch")

    def bind(self, model, index):
        self.faces = index[model.faces[self.lookup]]
        require(self.faces.min() >= 0, "missing knee vertices")
        self.closed, self.rims = cap(self.faces, len(model.vertices))
        require(not len(reversed_faces(model.vertices, self.faces)), "reversed knee at bind")

    def measure(self, points, joints, frame):
        centre = joints[self.knee]
        u, d = (unit(joints[h]-centre) for h in (self.hip, self.foot))
        p = points - centre
        # Use the real surface only. Preserve the original triangle addresses.
        hits = sorted(intersections(p, self.faces))
        bad = reversed_faces(p, self.faces)
        examples = [dict(pair=[int(self.lookup[a]), int(self.lookup[b])],
                         first_centroid_mm=(1000*p[self.faces[a]].mean(axis=0)).tolist())
                    for a, b in hits[:3]]

        q = np.vstack([p, *(p[loop].mean(axis=0) for loop in self.rims)])
        bulk = volume(q, self.closed)
        require(bulk > 0., "inverted patch volume")
        areas = [section(q, self.closed, scale*self.size*way, way, divide)
                 for way, divide in [(u, u-d), (d, d-u)] for scale in CUTS]
        return dict(frame=frame, side=self.side, requested_deg=self.demand[frame],
                    rotation_deg=float(self.angles[frame]),
                    hip_knee_foot_bend_deg=float(np.degrees(np.arccos(np.clip(-u @ d, -1., 1.)))),
                    triangles=len(self.faces), hits=len(hits), examples=examples, reversed=len(bad),
                    reversed_examples=self.lookup[bad[:4]].tolist(), capped_m3=bulk, sections_m2=areas)


def changes(row, rest):
    row["volume_ratio"] = row["capped_m3"] / rest["capped_m3"]
    row["section_ratios"] = [x / y if x and y else None
                             for x, y in zip(row["sections_m2"], rest["sections_m2"], strict=True)]


def sample(path, receipt, binary):
    report = load_file(path.with_suffix(".json"))
    verify(report, path)
    keys = poses()["keys"]
    require(compare_digest(report["program_sha256"], binary) and matches(path, receipt["sha256"]) and
            receipt["keys"] == len(keys) and receipt["exit"] == 0, "wrong export receipt")
    model = Export(path)
    require(np.array_equal(model.times, np.arange(len(keys)) / FPS), "wrong time axis")
    limits = weight_range(model.channels)
    first = np.linalg.inv(model.binds)[:, :3, 3]
    mesh = model.strengths[0][0]
    names = model.doc["meshes"][mesh]["extras"]["targetNames"]
    tracks = model.channels[mesh, "weights"]
    knees = [Knee(model, side, first, keys, names, tracks) for side in SIDES]
    require(not (knees[0].mask & knees[1].mask).any(), "shared patch")
    vertices = np.flatnonzero(knees[0].mask | knees[1].mask)
    index = np.full(len(model.vertices), -1, dtype=int)
    index[vertices] = np.arange(len(vertices))
    model.vertices = model.vertices[vertices]
    model.indices = model.indices[vertices]
    model.weights = model.weights[vertices]
    model.targets = [target[vertices] for target in model.targets]
    for knee in knees:
        knee.bind(model, index)

    rows, rest = [], {}
    for active in [True, False]:
        if not active:
            # Leave every other shape and the complete skeletal motion intact.
            tracks = tracks.copy()
            for knee in knees:
                tracks[:, knee.columns] = 0.
            model.channels[mesh, "weights"] = tracks
        for i in range(len(keys)):
            points, joints = model.skin(i, 0.)
            for knee in knees:
                row = dict(active=active, **knee.measure(points, joints, i))
                if i == 0 and active:
                    rest[knee.side] = row
                changes(row, rest[knee.side])
                rows.append(row)
    return dict(person=ADULTS[path.stem], sha256=receipt["sha256"], weight_range=limits, rows=rows)


def summarize(data, active):
    rows = [r for r in data["rows"] if r["active"] is active]
    order = [(i, s) for i in range(len(poses()["keys"])) for s in SIDES]
    require([(r["frame"], r["side"]) for r in rows] == order, "incomplete sweep")
    ratios = [v for r in rows for v in r["section_ratios"] if v is not None]
    missing = len(order) * len(CUTS) * 2 - len(ratios)
    require(ratios and not missing, "missing knee section")
    volumes = [r["volume_ratio"] for r in rows]
    return dict(samples=len(rows), hits=sum(r["hits"] for r in rows),
                worst_hits=max(r["hits"] for r in rows), reversed=sum(r["reversed"] for r in rows),
                section_ratios=[min(ratios), max(ratios)], volume_ratio=[min(volumes), max(volumes)])


def inputs(report):
    require(report["fits"] == ADULTS and report["passed"] and report["rate_hz"] == FPS, "wrong export")
    rows = report["rows"]
    require([r["person"] for r in rows] == list(ADULTS) and all(r["passed"] for r in rows),
            "incomplete adult set")
    return rows


def read(args):
    request = args.files / "export.json"
    report = load_file(request)
    evidence = inputs(report)

    def one(name, receipt):
        data = sample(args.files / (name + ".glb"), receipt, report["program_sha256"])
        write(args.results / (name + ".json"), data)
        active = summarize(data, True)
        control = summarize(data, False)
        return dict(passed=not (active["hits"] or active["reversed"]),
                    sha256=data["sha256"], delivered=active, suppressed=control)

    args.results.mkdir(parents=True)
    rows = [attempt(one, name, row) for name, row in zip(ADULTS, evidence, strict=True)]
    sensitive = any(r.get("suppressed", {}).get("hits", 0) for r in rows)
    passed = all(r["passed"] for r in rows) and sensitive
    write(args.results / "report.json", dict(argv=sys.argv, script_sha256=digest(HERE),
          inputs_sha256=digest(request), program_sha256=report["program_sha256"], fits=ADULTS,
          section_distances=CUTS, order=["thigh", "calf"], angle_tolerance_deg=DEG_TOLERANCE,
          weight_tolerance=WEIGHT_TOLERANCE, rows=rows, sensitive=sensitive, passed=passed))
    print(json.dumps(dict(people=len(rows), sensitive=sensitive, passed=passed)), flush=True)
    return 0 if passed else 1


def attempt(operation, name, *args):
    try:
        row = dict(person=name, **operation(name, *args))
    except (AssertionError, ValueError, KeyError, IndexError, TypeError, OSError, subprocess.SubprocessError) as error:
        row = dict(person=name, passed=False, message=repr(error))
    print(json.dumps(row), flush=True)
    return row


def run(args):
    args.files.mkdir(parents=True)
    exe = args.people.resolve(strict=True)
    binary = digest(exe)

    def one(name):
        return dict(passed=True, **export(str(exe), args.files, name, binary))

    with ThreadPoolExecutor(args.jobs) as pool:
        rows = list(pool.map(lambda name: attempt(one, name), ADULTS))
    passed = len(rows) == len(ADULTS) and all(r["passed"] for r in rows)
    write(args.files / "export.json", dict(argv=sys.argv, program_sha256=binary,
          script_sha256=digest(HERE), fits=ADULTS, rate_hz=FPS, rows=rows, passed=passed))
    return 0 if passed else 1


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    actions = parser.add_subparsers(required=True)
    send = actions.add_parser("export")
    send.add_argument("files", type=Path)
    send.add_argument("--people", type=Path, required=True)
    send.add_argument("--jobs", type=int, default=2)
    send.set_defaults(task=run)
    receive = actions.add_parser("read")
    receive.add_argument("files", type=Path)
    receive.add_argument("results", type=Path)
    receive.set_defaults(task=read)
    args = parser.parse_args(sys.argv[sys.argv.index("--")+1:] if "--" in sys.argv else None)
    return args.task(args)


if __name__ == "__main__":
    sys.exit(main())
