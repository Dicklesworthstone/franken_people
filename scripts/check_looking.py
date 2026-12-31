"""Measure gaze, blinks and resting hands in exported portraits and clips.

python3 scripts/check_looking.py PROGRAM OUT
python3 scripts/check_looking.py --editor COMPLETED_EDITOR_RUN

Makes clips of a man and a woman and reads eyes, head and fingers from the exported skeleton and the
lids from the shapes of the head. It checks

- the peak speed of every jump of the eyes against 7 people with normal sight, within 10%,
- how closely the joints and both rendered globes aim at near, far and off-axis portrait targets,
- that both eyes meet at one place within 0.2 degrees, and at the place that a clip names while the
  body sways and moves its weight,
- that the head follows a large turn later than the eyes,
- the number of blinks a minute, that each one shuts both lids, and the time between them,
- that no finger is straight, and that the fingers trail the arm in a walk,
- that one seed gives the same file twice and another seed another one.

A stare without blinks must fail. OUT receives every export and report.json. The run fails after a
fault or when a part did not run.
"""
import argparse
from concurrent.futures import ProcessPoolExecutor
from hashlib import sha256
import json
from pathlib import Path
import subprocess
import sys

import numpy as np

import check_face as face
from check_margin import joint_frames
from check_motion_surface import Export, rotation

# Guadron and others 2023: speed gained per degree of a small jump, and the limit of large ones.
PER_DEG, FASTEST = 107., 616.
LIMITS = {"speed": .10, "meet_deg": .2, "blinks_per_min": (10, 20), "blink_apart_s": .7, "finger_deg": 15}
PEOPLE = {"man": "26y man 178cm 74kg", "woman": "26y woman 165cm 60kg"}
FINGERS = {"index": 2, "middle": 3, "ring": 4, "little": 5}


def make(program, kind, who, path, *args):
    p = subprocess.run([str(program), kind, who, *map(str, args), "-o", str(path), "--json"],
                       capture_output=True, text=True, check=False)
    if p.returncode:
        raise SystemExit(f"{kind} {args} exits {p.returncode}: {p.stderr[-500:]}")


class Skeleton:
    """World turns and places of named joints of a clip."""

    def __init__(self, path, meshes=None):
        self.clip = clip = Export(path, shared_meshes=meshes)
        self.names = [clip.doc["nodes"][j]["name"] for j in clip.joints]
        self.times = clip.times

    def chain(self, name):
        i, out = self.names.index(name), []
        while i is not None:
            out.append(i)
            i = self.clip.parents[i]
        return out[::-1]

    def world(self, name):
        """Turn (n,3,3) and place (n,3) of a joint at every key."""
        n = len(self.times)
        turn, place = np.repeat(np.eye(3)[None], n, axis=0), np.zeros((n, 3))
        for i in self.chain(name):
            node = self.clip.nodes[i]
            q = self.clip.channels.get((i, "rotation"), np.array([node.get("rotation", [0, 0, 0, 1])]))
            at = self.clip.channels.get((i, "translation"), np.array([node.get("translation", [0, 0, 0])]))
            place = place + np.einsum("nij,nj->ni", turn, np.broadcast_to(at, (n, 3)))
            turn = turn @ np.broadcast_to(np.array([rotation(v) for v in q]), (n, 3, 3))
        return turn, place


def eyes(skeleton):
    """Directions and places of both eyes, and the direction of the head."""
    # The file has Y up and Z to the front, so an eye at rest looks along Z.
    found = [skeleton.world(n) for n in ("eye.L", "eye.R")]
    head, _ = skeleton.world("head")
    return np.stack([t[:, :, 2] for t, _ in found], axis=1), np.stack([p for _, p in found], axis=1), head[:, :, 2]


def angle(a, b):
    return np.degrees(np.arctan2(np.linalg.norm(np.cross(a, b), axis=-1), np.sum(a * b, axis=-1)))


def meeting(ways, places):
    """Angle by which each eye misses the point where both lines of sight come closest."""
    a, b = ways[:, 0], ways[:, 1]
    w = places[:, 0] - places[:, 1]
    dot = lambda u, v: np.sum(u * v, axis=-1)
    d = 1 - dot(a, b) ** 2
    s = (dot(a, b) * dot(b, w) - dot(a, w)) / d
    t = (dot(b, w) - dot(a, b) * dot(a, w)) / d
    point = .5 * (places[:, 0] + s[:, None] * a + places[:, 1] + t[:, None] * b)
    miss = max(angle(point - places[:, k], ways[:, k]).max() for k in (0, 1))
    far = np.linalg.norm(point - places.mean(axis=1), axis=1)
    return float(miss), [float(v) for v in np.percentile(far, [0, 50, 100])]


def jumps(gaze, times):
    """Size, peak speed, first and last key of every quick turn."""
    speed = angle(gaze[1:], gaze[:-1]) / np.diff(times)
    quick, out, i = speed > 25, [], 0
    while i < len(quick):
        if not quick[i]:
            i += 1
            continue
        j = i
        while j < len(quick) and quick[j]:
            j += 1
        if i > 0 and j < len(quick):
            out.append((float(angle(gaze[j], gaze[i])), float(speed[i:j].max()), i, j))
        i = j
    return out


def gaze_faults(found):
    faults = []
    if len(found["jumps"]) < 8:
        faults.append(f"only {len(found['jumps'])} jumps of the eyes")
    for j in found["jumps"]:
        if abs(j["speed_deg_s"] / j["known_deg_s"] - 1) > LIMITS["speed"]:
            faults.append(f"a jump of {j['deg']:.1f} deg peaks at {j['speed_deg_s']:.0f} deg/s, people at {j['known_deg_s']:.0f}")
    return faults


def blink_faults(found):
    low, high = LIMITS["blinks_per_min"]
    faults = []
    if not low <= found["blinks_per_min"] <= high:
        faults.append(f"{found['blinks_per_min']:.1f} blinks a minute")
    if found["blinks"] and found["least_shut"] < .999:
        faults.append(f"a blink stops at {found['least_shut']:.3f}")
    if found["least_apart_s"] is not None and found["least_apart_s"] < LIMITS["blink_apart_s"]:
        faults.append(f"two blinks {found['least_apart_s']:.2f} s apart")
    return faults


def look(program, out, name, seeds, clip=None):
    """Jumps of the eyes at 240 keys a second, over several short stands or one given clip."""
    found, miss, distance, lags = [], 0., [], []
    for seed in seeds:
        path = out / f"{name}-{'stare' if clip else 'eyes'}-{seed}.glb"
        motion = ("--clip", clip) if clip else ("--motion", "stand", "--seed", seed, "--seconds", 7.4)
        make(program, "animate", PEOPLE[name], path, *motion, "--fps", 240)
        s = Skeleton(path)
        ways, places, head = eyes(s)
        off, far = meeting(ways, places)
        miss = max(miss, off)
        distance.append(far)
        gaze = ways.mean(axis=1)
        gaze /= np.linalg.norm(gaze, axis=1)[:, None]
        for deg, speed, i, j in jumps(gaze, s.times):
            # Smaller ones last fewer than five keys.
            if deg < 1.5:
                continue
            known = deg / (1 / PER_DEG + deg / FASTEST)
            found.append({"seed": seed, "at_s": float(s.times[i]), "takes_s": float(s.times[j] - s.times[i]),
                          "deg": deg, "speed_deg_s": speed, "known_deg_s": known})
            if deg > 9 and s.times[i] < 6.6:
                turned = angle(head[i:i + 150], head[i][None])
                if turned.max() > 1:
                    half = np.argmax(turned > .5 * turned.max())
                    lags.append(float((half - .5 * (j - i)) / 240))
    return {"jumps": found, "meet_deg": miss, "meet_m": distance, "head_later_s": lags}


def aimed(program, out, name):
    """Angle by which each eye misses a place that needs the head, in a person who moves the weight."""
    place = [.7, -.6, 1.25]
    path = out / f"{name}-aimed.json"
    keys = [{"time_s": t, "pose": {}} for t in (0, 30)]
    path.write_text(json.dumps({"keys": keys, "alive": {"seed": 5, "shifts": True}, "look": {"seed": 5, "wander": 0, "at_m": place}}),
                    encoding="utf8")
    make(program, "animate", PEOPLE[name], path.with_suffix(".glb"), "--clip", path, "--fps", 12)
    s = Skeleton(path.with_suffix(".glb"))
    ways, places, _ = eyes(s)
    goal = np.array([place[0], place[2], -place[1]])
    return {"place_m": place, "miss_deg": float(max(angle(goal - places[:, k], ways[:, k]).max() for k in (0, 1))),
            "head_moves_mm": float(1000 * np.ptp(places.mean(axis=1), axis=0).max())}


def lids(program, out, name, tag, *motion):
    path = out / f"{name}-lids-{tag}.glb"
    make(program, "portrait", PEOPLE[name], path, *motion, "--fps", 60)
    head = Export(path, shared_meshes=("face", "pinna_L", "pinna_R"))
    seconds = float(head.times[-1])
    shut = {}
    for mesh, weights in head.strengths:
        names = head.doc["meshes"][mesh].get("extras", {}).get("targetNames", [])
        values = head.channels.get((mesh, "weights"))
        for k, n in enumerate(names):
            if n.endswith(".lid_close"):
                shut[n.split(".")[0]] = values[:, k] if values is not None else np.full(len(head.times), weights[k])
    starts, peaks = [], []
    if len(shut) == 2:
        both = np.minimum(shut["left"], shut["right"])
        i = 0
        while i < len(both):
            j = i
            while j < len(both) and both[j] > .5:
                j += 1
            if j > i:
                starts.append(float(head.times[i]))
                peaks.append(float(both[i:j].max()))
            i = j + 1
    apart = np.diff(starts)
    return {"seconds": seconds, "blinks": len(starts), "blinks_per_min": 60 * len(starts) / seconds, "at_s": starts,
            "least_shut": min(peaks, default=0.), "least_apart_s": float(apart.min()) if len(apart) else None}


def hands(program, out, name):
    """Bend of each finger's middle joint in a walk, and how late it follows the arm."""
    path = out / f"{name}-walk.glb"
    make(program, "animate", PEOPLE[name], path, "--motion", "walk", "--seconds", 4, "--look", 3, "--fps", 60)
    s = Skeleton(path)
    bend = {}
    for side in ("left", "right"):
        for finger, number in FINGERS.items():
            inner, outer = (s.world(f"finger{number}-{k}.{side[0].upper()}")[0] for k in (1, 2))
            turn = np.einsum("nji,njk->nik", inner, outer)
            bend[f"{side}.{finger}"] = np.degrees(np.arccos(np.clip((np.trace(turn, axis1=1, axis2=2) - 1) / 2, -1, 1)))
    # The long axis of the upper arm swings to the front and back.
    arm = s.world("upperarm01.L")[0][:, 2, 1]
    curl = bend["left.middle"]
    late = np.arange(31)
    fit = [abs(np.corrcoef(arm[:len(arm) - k], curl[k:])[0, 1]) for k in late]
    ways, places, _ = eyes(s)
    return {"least_bend_deg": {k: float(v.min()) for k, v in bend.items()}, "sway_deg": float(np.ptp(curl)),
            "late_s": float(late[np.argmax(fit)] / 60), "meet_deg": meeting(ways, places)[0]}


def still_eyes(path, at_m):
    """Angle to a shared target from each exported corneal pole and eye joint."""
    f = face.File(path)
    doc = f.doc
    face.need(not doc.get("animations"), "expected one posed portrait")
    nodes, skin = doc["nodes"], doc["skins"][0]
    joints = skin["joints"]
    names = [nodes[i]["name"] for i in joints]
    world = joint_frames(nodes, joints)
    inverse = f.table(skin["inverseBindMatrices"]).astype(float).reshape(-1, 4, 4).transpose(0, 2, 1)
    face.need(inverse.shape == world.shape, "invalid inverse binds")
    goal = np.array([at_m[0], at_m[2], -at_m[1]])
    face.need(np.isfinite(goal).all(), "invalid target")
    result = {}
    for side in ("L", "R"):
        joint = world[names.index("eye." + side)]
        node, = [n for n in nodes if "mesh" in n and doc["meshes"][n["mesh"]]["name"] == "globe_" + side]
        face.need(node.get("skin") == 0, "missing eye skin")
        mesh = face.Mesh(f, node["mesh"])
        draw, = doc["meshes"][node["mesh"]]["primitives"]
        uv = f.table(draw["attributes"]["TEXCOORD_0"])
        poles = np.flatnonzero((uv == .5).all(axis=1))
        face.need(poles.shape == (2,), "missing poles on globe")
        back, front = poles[np.argsort(mesh.points[poles, 2])]
        points = mesh.at(node.get("weights", mesh.strengths), world @ inverse)
        axis = points[front] - points[back]
        face.need(np.isfinite(points).all() and np.linalg.norm(axis) > 0, "invalid globe")
        face.need(np.linalg.norm(goal - points[front]) > 0 and
                  np.linalg.norm(goal - joint[:3, 3]) > 0, "undefined target ray")
        result[side] = {
            "joint_deg": float(angle(joint[:3, 2], goal - joint[:3, 3])),
            "globe_deg": float(angle(axis, goal - points[front])),
        }
    return result


def check_still(path, target, label, faults):
    eyes = still_eyes(path, target)
    other = still_eyes(path, (target[0] + .35, *target[1:]))
    for side, measures in eyes.items():
        for key, miss in measures.items():
            if not miss <= LIMITS["meet_deg"]:
                faults.append(f"{label} {side} {key} misses by {miss:.3f} deg")
            if not other[side][key] > LIMITS["meet_deg"]:
                faults.append(f"{label} {side} {key} accepts the wrong target")
    return dict(file=path.name, sha256=sha256(path.read_bytes()).hexdigest(),
                at_m=target, eyes=eyes, shifted_350mm=other)


def editor(out):
    """Read the downloaded files against the lens positions, not the requested aim."""
    receipt = json.loads((out / "check.json").read_bytes())
    face.need(receipt.get("ok") is True, "editor check did not finish")
    faults, results = [], {}
    for label in ("portrait-adult", "portrait-woman"):
        shot, = [s for s in receipt["captures"] if s["file"] == label]
        x, y, z = shot["first"]["optical"]["position"]
        target = [x, -z, y]
        row = check_still(out / f"{label}.glb", target, label, faults)
        download, = [d for d in receipt["downloads"] if d["file"] == row["file"]]
        if download["sha256"] != row["sha256"]:
            faults.append(f"{label}: saved GLB has changed")
        if not np.allclose(target, shot["portrait"]["at_m"], atol=1.e-6, rtol=0):
            faults.append(f"{label}: the lens and aim disagree")
        results[label] = row
    print(json.dumps(dict(replay=["python3", *sys.argv], wasm=receipt["wasm"], people=results,
                          meet_deg=LIMITS["meet_deg"], faults=faults, exit=int(bool(faults))), indent=1))
    raise SystemExit(bool(faults))


def portraits(program, out, name, faults):
    result = {}
    height = 1.64 if name == "man" else 1.53
    for label, target, turn in [
        ("near", (0, -.53, height), 0),
        ("far", (.18, -4., height + .28), 0),
        ("turned", (-.07, -.95, height - .11), 8),
    ]:
        path = out / f"{name}-{label}.glb"
        args = ["--look-at", ",".join(map(str, target)), "--set", f"gaze={turn}"]
        make(program, "portrait", PEOPLE[name], path, *args)
        result[label] = dict(check_still(path, target, label, faults), args=args)
    return result


def person(job):
    program, out, name, first = job
    faults, result = [], {"request": PEOPLE[name]}
    result["portraits"] = portraits(program, out, name, faults)
    result["look"] = look(program, out, name, range(first, first + 4))
    faults += gaze_faults(result["look"])
    if not result["look"]["meet_deg"] <= LIMITS["meet_deg"]:
        faults.append(f"the eyes miss each other by {result['look']['meet_deg']:.2f} deg")
    result["aimed"] = aimed(program, out, name)
    if not result["aimed"]["miss_deg"] <= LIMITS["meet_deg"]:
        faults.append(f"the eyes miss the place by {result['aimed']['miss_deg']:.2f} deg")
    if not result["aimed"]["head_moves_mm"] > 20:
        faults.append("the head holds still, so the aim shows nothing")
    lags = result["look"]["head_later_s"]
    if not lags or min(lags) <= .03:
        faults.append(f"the head does not follow late: {lags}")
    result["lids"] = lids(program, out, name, "wait", "--motion", "wait", "--seconds", 20, "--seed", first)
    faults += blink_faults(result["lids"])
    result["hands"] = hands(program, out, name)
    low = min(result["hands"]["least_bend_deg"].values())
    if low < LIMITS["finger_deg"]:
        faults.append(f"a finger bends by only {low:.1f} deg")
    if not 0 < result["hands"]["late_s"] < .5:
        faults.append(f"the fingers follow the arm after {result['hands']['late_s']:.2f} s")
    # A stare, which the same checks must refuse.
    stare = out / f"{name}-stare.json"
    keys = [{"time_s": t, "pose": {}} for t in (0, 7.4)]
    stare.write_text(json.dumps({"keys": keys, "look": {"seed": 1, "wander": 0, "blinks_per_min": 0}}), encoding="utf8")
    frozen = gaze_faults(look(program, out, name, [0], stare))
    asleep = blink_faults(lids(program, out, name, "stare", "--clip", stare))
    result["stare"] = frozen + asleep
    if not frozen or not asleep:
        faults.append("a stare passes")
    files = [out / f"{name}-eyes-{first}.glb"]
    for seed in (first, first + 1):
        files.append(out / f"{name}-again-{seed}.glb")
        make(program, "animate", PEOPLE[name], files[-1], "--motion", "stand", "--seed", seed, "--seconds", 7.4, "--fps", 240)
    first_run, second_run, other = [p.read_bytes() for p in files]
    if first_run != second_run or second_run == other:
        faults.append("the seed does not decide the motion")
    return name, {**result, "faults": faults}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--editor", action="store_true", help="read a completed check_editor.mjs run")
    parser.add_argument("program", type=Path, nargs="?", help="path to the trusted people executable")
    parser.add_argument("out", type=Path)
    args = parser.parse_args()
    if args.editor:
        if args.program is not None:
            parser.error("--editor takes just the directory of the completed editor run")
        editor(args.out)
    if args.program is None:
        parser.error("expected the people executable and an output directory")
    program, out = args.program.resolve(strict=True), args.out
    if not program.is_file():
        parser.error("expected a regular executable")
    digest = sha256(program.read_bytes()).hexdigest()
    version = subprocess.run([program, "--version"], capture_output=True, text=True,
                             check=True, timeout=60).stdout.strip()
    out.mkdir(parents=True, exist_ok=False)
    with ProcessPoolExecutor(2) as pool:
        results = dict(pool.map(person, [(program, out, n, 1 + 10 * i) for i, n in enumerate(PEOPLE)]))
    faults = [f"{name}: {f}" for name, r in results.items() for f in r["faults"]]
    if results.keys() != PEOPLE.keys():
        faults.append("a person is missing")
    if digest != sha256(program.read_bytes()).hexdigest():
        faults.append("the people executable changed during the study")
    report = {
        "replay": ["python3", *sys.argv], "program": version, "program_sha256": digest,
        "limits": LIMITS, "people": results, "faults": faults, "exit": int(bool(faults)),
    }
    (out / "report.json").write_text(json.dumps(report, indent=1), encoding="utf8")
    for name, r in results.items():
        found = r["look"]["jumps"]
        peak = max(x for trial in r["portraits"].values() for eye in trial["eyes"].values()
                   for x in eye.values())
        off = max((abs(j["speed_deg_s"] / j["known_deg_s"] - 1) for j in found), default=float("nan"))
        print(f"{name}: still portraits within {peak:.4f} deg | {len(found)} jumps, speed within {100 * off:.1f}% | eyes meet within {r['look']['meet_deg']:.3f} deg"
              f" and the named place within {r['aimed']['miss_deg']:.3f}"
              f" | {r['lids']['blinks']} blinks in {r['lids']['seconds']:.0f} s"
              f" | fingers bend at least {min(r['hands']['least_bend_deg'].values()):.0f} deg, {r['hands']['late_s']:.2f} s after the arm")
    print(f"{len(faults)} faults for {len(results)} people. Report: {out / 'report.json'}")
    for f in faults:
        print("FAULT", f)
    raise SystemExit(bool(faults))


if __name__ == "__main__":
    main()
