"""Acquire on one adult, then replay the exact addresses in three saved exports.

python3 scripts/study_sites.py target/release/people out/sites
python3 scripts/study_sites.py --verify out/sites
"""
import argparse
from copy import deepcopy
from hashlib import sha256
import json
from pathlib import Path
import sys
from time import monotonic

import numpy as np

from check_sites import (FRAME, READBACK_LIMITS, compare, decode, need, reconstruct,
                         validate_index, validate_source, xyz)
from study_command import command, digest
from study_files import matches, read, store

HERE = Path(__file__).resolve().parent
# The failed nearest-point control was measured with this hand posture.
# Keep it reproducible when the studio's relaxed standing preset changes.
START = HERE.parent/"crates/franken-people/tests/finger-curl-start.json"
SOURCES = ["study_sites.py", "check_sites.py", "check_motion_surface.py",
           "study_command.py", "study_files.py"]
SCHEMA = "frankenpeople.site-study/1"
# SHA-256 of the three original ordered SCLBODY4 vertex records, each
# containing rest micrometres, joint indices and packed weights. A change
# elsewhere on the shell can renumber these triangles. Find exactly the
# same patch for a fresh acquisition, never migrate a saved address.
PATCHES = {
    "tip": "17c915e8393acc72a67f143b5557dd12d4b806015d9501906329fe8ae6e1a157",
    "pad": "e0a12f6ddbae93dc99eb1afab104281450b5cb0179bfb3b25ffc1202a57d812b",
    "thumb": "76cc472c54c6ad69bd92929bbf5ad16fcb876bf6814e15883888e86e35baca77",
    "wrist": "88c1006615510da3691698701b543538bed3cc34c035dea046f8fadd5ff0030e",
    "elbow": "501ad27ab461a18be6d0bd63718bfbf93279e5bac3431df93796b6b202490d2f",
    "sole": "36c6fa8301085f79699495cd2fa488b3d1394f679ee32e18ead6b42ec0c3c555",
    "shoulder": "21cfeace17ef9e8cc421046609a445eb9a12fff0d2fb801c08625a48f1f5c2a7",
    "crown": "f376d982aff6e9ba8542a2105e1b97a8ef1f31c34c3d0838f0e51dac48c6248e"
}
# Body 17 replaced ten thumb rings with a saddle and reshaped the pads.
# Relative to the first left digit1 vertex, tip = (238, 286, 285) and
# pad = (942, 943, 991). Thumb uses (253, 254, 302) in digit0. The same
# corners in the same order now have different rest coordinates.
HAND_17 = {
    "tip": "03f73554444db21d432e4b8de2c73782062d35c6fdc30fd2eac1a2f06565618f",
    "pad": "ce3fecbefb60d3a98e5fa8e6d9f5a21c947bce31e9fa84533acae7eaa166f20d",
    "thumb": "4f4f23dacb8d214b219bd24859ce1a4e97193714f41b5f00a470f6eb09dd74fc",
}

EXPORTS = dict(full_weights=["--full-weights"], four_weights=["--detail", "surface"],
               person=["--detail", "person"])
TARGETS = [*EXPORTS, "collider", "medium", "light", "clothing"]
KEYS = [(0., "stand"), (1., "curl"), (1.75, "stand"), (2.5, "reach"),
        (3.5, "pinch"), (4.5, "squat")]
FPS = 4
NOTE = "Synthetic kinematic patch test. No force history."
LOAD = dict(force_n=[3., -6., 4.], origin_m=[0.2, -0.1, 0.3],
            offset=dict(local_m=[0.002, -0.001, 0.004], rate_m_s=[0., 0., 0.0002]),
            query_weight_rates_s_inv=[-0.25, -0.5, 0.75])


def locate(vertices, faces, patches, revised=None):
    """Accept a complete authored hand, never a mixture of two revisions."""
    revised = revised or {}
    need(revised.keys() <= patches.keys(), "unknown revised patch")
    wanted = {value: (name, group is revised)
              for group in (patches, revised) for name, value in group.items()}
    need(len(patches) + len(revised) == len(wanted), "duplicate fixture patch")
    found = {}
    changed = set()
    # Bound the temporary gather even on a high resolution shell.
    for first in range(0, len(faces), 8192):
        block = vertices[faces[first:first+8192]]
        for index, triangle in enumerate(block, first):
            match = wanted.get(sha256(triangle).hexdigest())
            if match is not None:
                name, is_revised = match
                need(name not in found, f"ambiguous fixture patch {name}")
                found[name] = index
                if is_revised:
                    changed.add(name)
    need(found.keys() == patches.keys(), f"missing fixture patches {sorted(patches.keys()-found.keys())}")
    need(not changed or changed == revised.keys(), "mixed fixture revisions")
    return {name: found[name] for name in patches}


def addresses(path):
    raw = path.read_bytes()
    need(raw[:8] == b"SCLBODY4", "expected the original body pack")
    start = 12 + int.from_bytes(raw[8:12], "little")
    need(12 < start <= len(raw), "invalid body header length")
    try:
        header = json.loads(raw[12:start])
    except ValueError as err:
        raise ValueError(f"invalid body header in {path}") from err
    n, m = header["vertices"], header["faces"]
    need(0 < n and 0 < m and start+39*n+12*m <= len(raw), "invalid patch table")
    vertices = np.frombuffer(raw, dtype="u1", count=n*39, offset=start).reshape(n, 39)
    faces = np.frombuffer(raw, dtype="<u4", count=m*3, offset=start+n*39).reshape(m, 3)
    need(faces.max() < n, "invalid patch index")
    found = locate(vertices, faces, PATCHES, HAND_17)
    signatures = {name: sha256(vertices[faces[i]]).hexdigest() for name, i in found.items()}
    return sha256(raw).hexdigest(), found, signatures


def cli(out, program, label, action, *options):
    receipt = command(out, label, program, action, "--example", "adult", "--json", *options)
    result = read(receipt)
    need(result["ok"] and result["command"] == action and not result["dry_run"], f"failed {action}")
    return result["data"]


def artifact(out, program, basis, label, action, path, *options):
    data = cli(out, program, label, action, "-o", path, *options)
    output = data["artifact"]
    need(output["published"] and matches(path, output["sha256"]), f"wrong {label} output")
    need(data["fit"]["basis_sha256"] == basis, "different basis, check the fixture addresses")
    return data


def make_clip(out, program, basis):
    with (out/"start.json").open("xb") as f:
        f.write(START.read_bytes())
    poses = {}
    for name, options in dict(stand=[], reach=[], pinch=["--pinch", "left=index"], squat=[]).items():
        preset = "stand" if name == "pinch" else name
        file = out/(name+".json")
        start = ["--pose-file", out/"start.json"] if name == "stand" else ["--preset", preset]
        data = artifact(out, program, basis, "pose-"+name, "pose", file, *start, *options)
        poses[name] = read(file)["pose"]
        need(poses[name] == data["pose"], "different saved pose")
    poses["curl"] = deepcopy(poses["stand"])
    poses["curl"]["angles_deg"]["left.index"] = 90.
    return dict(keys=[dict(time_s=t, pose=poses[name]) for t, name in KEYS],
                note=NOTE, easing="linear")


def points(model, triangles):
    marks = np.asarray([model.faces[i] for i in triangles.values()])
    return xyz(model.skin(0, 0.)[0][marks].mean(axis=1))


def acquisition(out, program, triangles):
    models, _ = decode(out/"full_weights.glb", "full_weights")
    places = points(models["Fitted surface"], triangles)
    requests = [dict(name=name, address=dict(kind="capture", point_m=p.tolist(), uncertainty_m=0.0001))
                for name, p in zip(triangles, places, strict=True)]
    store(out/"acquire.json", dict(sites=requests))
    start = out/"start.json"
    data = cli(out, program, "acquired", "sites", "--sites", out/"acquire.json", "--pose-file", start)
    saved = {}
    for row in data["sites"]:
        site = row["trace"]["site"]
        name = row["name"]
        need(site == row["capture"]["site"] and site["triangle"] == triangles[name],
             f"acquired another triangle for {name}")
        need(row["capture"]["pose_sha256"] == row["trace"]["samples"][0]["pose_sha256"],
             "different acquisition frames")
        saved[name] = site
    need(set(saved) == triangles.keys(), "missing acquisition")
    # Preserve a failing detector on this very export. No new material
    # address is accepted from this second search.
    old = ",".join(map(str, places[0].tolist()))
    cli(out, program, "initial", "probe", "--pose-file", start, "--point", old)
    cli(out, program, "repeated", "probe", "--pose-file", start, "--set", "left.index=90", "--point", old)
    return saved


def request_for(saved, target):
    requests = []
    for name in PATCHES:
        loads = [dict(sample=k, load=LOAD) for k in (0, 2, 12, 16)] if name in ("tip", "elbow") else []
        requests.append(dict(name=name, address=dict(kind="saved", site=saved[name]), loads=loads))
    return dict(target=target, sites=requests)


def run(out, program, basis, triangles):
    store(out/"motion.json", make_clip(out, program, basis))
    options = ["--clip", out/"motion.json", "--fps", FPS]
    for level, flags in EXPORTS.items():
        artifact(out, program, basis, "export-"+level, "animate", out/(level+".glb"), *options, *flags)
    saved = acquisition(out, program, triangles)
    for target in TARGETS:
        file = out/(target+"-requests.json")
        store(file, request_for(saved, target))
        cli(out, program, "follow-"+target, "sites", "--sites", file, *options)


def inventory(out):
    files = {}
    for path in sorted(out.iterdir()):
        need(path.is_file() and not path.is_symlink(), "unexpected input in the evidence directory")
        if path.name != "report.json":
            files[path.name] = digest(path)
    return files


def replay(out, label):
    record = read(out/(label+".json"))
    log = out/(label+".log")
    need(record["exit_status"] == 0 and matches(log, record["stdout_sha256"]) and
         matches(out/(label+".log.err"), record["stderr_sha256"]), f"damaged command {label}")
    data = read(log)
    need(data["ok"] and not data["dry_run"], f"failed command {label}")
    return data["data"]


def control(out, full, triangles):
    original = replay(out, "initial")["contacts"][0]
    bad = replay(out, "repeated")["contacts"][0]
    distance = float(np.linalg.norm(full["tip"]["point"][FPS]-bad["closest_m"]))
    need(original["triangle"] == triangles["tip"] and original["dominant_joint"] == "finger2-3.L"
         and bad["dominant_joint"] == "finger3-3.L" and distance > 0.08,
         "failed to reproduce nearest-point control")
    return dict(from_triangle=original["triangle"], other_triangle=bad["triangle"],
                distance_m=distance, at_s=1., expected_failure=True)


def verify(out, result):
    triangles = result["source_triangles"]
    # Validate the saved inputs, too. A different clip or a renamed request
    # must not pass just because the GLB is internally consistent.
    clip = read(out/"motion.json")
    poses = {}
    for name in ("stand", "reach", "pinch", "squat"):
        file = out/(name+".json")
        record = replay(out, "pose-"+name)
        need(matches(file, record["artifact"]["sha256"]), "changed pose")
        poses[name] = read(file)["pose"]
        need(poses[name] == record["pose"], "changed pose data")
    need(matches(out/"start.json", result["start_sha256"]) and poses["stand"] == read(START),
         "changed start of finger curl")
    poses["curl"] = deepcopy(poses["stand"])
    poses["curl"]["angles_deg"]["left.index"] = 90.
    need(clip == dict(keys=[dict(time_s=t, pose=poses[name]) for t, name in KEYS],
                      note=NOTE, easing="linear"), "changed motion")
    saved = {}
    acquired = replay(out, "acquired")["sites"]
    queries = read(out/"acquire.json")["sites"]
    for obs, query in zip(acquired, queries, strict=True):
        name = obs["name"]
        hit = obs["capture"]
        site = obs["trace"]["site"]
        need(site == hit["site"] and site["triangle"] == triangles[name]
             and hit["coordinate_frame"] == FRAME and
             hit["pose_sha256"] == obs["trace"]["samples"][0]["pose_sha256"]
             and query == dict(name=name, address=dict(kind="capture", point_m=hit["query_m"],
                                                        uncertainty_m=0.0001))
             and site["uncertainty_m"] == 0.0001, "different acquisition or uncertainty")
        saved[name] = site
    need(len(saved) == len(acquired) == len(triangles), "missing address")
    times = np.arange(19)/FPS
    levels = result["levels"]
    pose_keys = None
    for level in TARGETS:
        result["current"] = level
        begin = monotonic()
        if level in EXPORTS:
            file = out/(level+".glb")
            receipt = replay(out, "export-"+level)
            need(receipt["artifact"]["published"] and matches(file, receipt["artifact"]["sha256"]),
                 f"{level} changed animation")
            models, extras = decode(file, level)
            need(extras["shapeBasis"] == result["basis_sha256"] and extras["note"] == NOTE and
                 extras["id"] == receipt["person"]["id"] and extras["playback"] == receipt["playback"],
                 "changed source motion")
            need(np.array_equal(next(iter(models.values())).times, times), "unexpected key count")
            result["exports"][level] = dict(sha256=receipt["artifact"]["sha256"], bytes=file.stat().st_size,
                                            model=extras["model"], portrait=extras.get("portrait"))
            if level != "person":
                validate_source(models["Fitted surface"], saved)
            if level == "full_weights":
                need(np.array_equal(points(models["Fitted surface"], triangles), [x["address"]["point_m"] for x in queries]),
                     "acquisition points do not match the inspection export")
                full = reconstruct(models, saved, True)
                original = extras
                result["nearest_control"] = control(out, full, triangles)
        else:
            extras = original
        report = replay(out, "follow-"+level)
        request = request_for(saved, level)
        need(read(out/(level+"-requests.json")) == request, f"{level} changed request")
        mapped = validate_index(report, saved, extras, times, level)
        keys = [s["pose_sha256"] for s in report["sites"][0]["trace"]["samples"]]
        if pose_keys is None:
            pose_keys = keys
        need(keys == pose_keys and all(r["capture"]["pose_sha256"] == keys[0] for r in acquired),
             "inconsistent acquisition or replay pose")
        wanted = set(triangles) if level in EXPORTS or level == "collider" else set()
        if level == "person":
            wanted.remove("crown")
        need(set(mapped) == wanted, f"{level} missing or invented correspondence")
        if level == "collider":
            tracks = full
        elif level in EXPORTS:
            tracks = reconstruct(models, mapped, False)
            del models
        else:
            tracks = {}
        items = {}
        for row, req in zip(report["sites"], request["sites"], strict=True):
            name = row["name"]
            need(name == req["name"], "sites reordered")
            items[name] = compare(tracks, full, row, req["loads"])
        levels[level] = dict(coverage=report["coverage"], mapped=len(mapped),
                             unresolved=sorted(triangles.keys()-mapped.keys()), sites=items,
                             readback_s=monotonic()-begin)
        print(level, len(mapped), "mapped,", len(triangles)-len(mapped), "unresolved", flush=True)
    # A fixture with just single-influence points could not detect an
    # accidental substitution of the full surface for the four-lane export.
    shoulder = levels["four_weights"]["sites"]["shoulder"]["representation"]
    need(max(shoulder["point_m"]) > READBACK_LIMITS["point_m"], "missing compaction control")
    result["times_s"] = times.tolist()
    result["pose_sha256"] = pose_keys
    result["verified"] = len(levels)
    result["unverified"] = 0
    result.pop("current")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("people", type=Path, nargs="?")
    parser.add_argument("out", type=Path)
    parser.add_argument("--verify", action="store_true")
    parser.add_argument("--basis", type=Path, default=HERE.parent/"assets/body.fpsolid",
                        help="native body pack used to compile this executable")
    args = parser.parse_args()
    if not __debug__ or args.verify == bool(args.people):
        parser.error("enable assertions and give either PROGRAM OUT or --verify OUT")
    out = args.out.resolve()
    if not args.verify:
        out.mkdir(parents=True)
    result = dict(schema=SCHEMA, argv=sys.argv, start_sha256=digest(START),
                  scripts={s: digest(HERE/s) for s in SOURCES}, exports={}, levels={},
                  limits=READBACK_LIMITS, verified=0, unverified=len(TARGETS), failed=0, exit_status=1)
    start = monotonic()
    try:
        basis, triangles, patches = addresses(args.basis)
        result.update(basis_sha256=basis, source_triangles=triangles, patch_sha256=patches)
        if args.verify:
            prior = read(out/"report.json")
            need(prior["schema"] == SCHEMA and prior["exit_status"] == 0 and
                 prior["scripts"] == result["scripts"] and matches(START, prior["start_sha256"]),
                 "different reader, changed fixture or incomplete study")
            need(inventory(out) == prior["files"], "saved files changed")
        else:
            program = args.people.resolve()
            result["program_sha256"] = digest(program)
            run(out, program, basis, triangles)
            need(matches(program, result["program_sha256"]), "changed CLI")
            result["files"] = inventory(out)
        verify(out, result)
        if args.verify:
            for level, measured in result["levels"].items():
                for field in ("mapped", "unresolved", "coverage", "sites"):
                    need(measured[field] == prior["levels"][level][field], f"changed {level} {field}")
            for field in ("times_s", "pose_sha256", "exports", "nearest_control", "limits",
                          "verified", "unverified", "failed", "source_triangles", "basis_sha256", "patch_sha256"):
                need(result[field] == prior[field], f"changed {field}")
        need(matches(args.basis, basis), "changed body pack")
        need(all(matches(HERE/s, sha) for s, sha in result["scripts"].items()), "changed reader")
        result["exit_status"] = 0
    except Exception as exc:
        result["failed"] = int("current" in result and result["current"] not in result["levels"])
        result["verified"] = len(result["levels"])
        result["unverified"] = len(TARGETS) - result["verified"] - result["failed"]
        result["first_failure"] = f"{type(exc).__name__} {exc}"
        print(result["first_failure"], file=sys.stderr)
    finally:
        result["elapsed_s"] = monotonic()-start
        if not args.verify:
            store(out/"report.json", result)
    return result["exit_status"]


if __name__ == "__main__":
    raise SystemExit(main())
