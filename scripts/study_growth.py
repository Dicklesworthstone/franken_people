"""Build the offline growth comparison from real GLBs and four-view captures.

python3 scripts/study_growth.py out/growth out/measurements out/views out/growth.html --render
Omit --render to verify and reuse an existing set of frames.
Add --calipers to include four views of each measurement posture.
An incomplete arm cut leaves a diagnostic page and fails the command.
"""
import argparse
from hashlib import sha256
import json
import math
from pathlib import Path
import subprocess

from body_views import body_views, check_renderer
from check_juvenile import Chart, measure
from check_motion_surface import Export
from measure_growth import AGES, read


ROOT = Path(__file__).resolve().parents[1]
ANGLES = (0, 90, 180, -90)
SIZE = (610, 704)
SCALE = 1.18


def capture(model, folder, depth=None):
    shots = ",".join(f"body:{a}:0:0:{SCALE}:11" for a in ANGLES)
    focus = [] if depth is None else [f"--body-focus-z-m={depth}"]
    subprocess.run(["node", "scripts/studio.mjs", str(model.resolve()), "--capture",
                    str(folder.resolve()), "--width", str(SIZE[0]), "--height", str(SIZE[1]),
                    "--light", "window", "--preset", "studio", "--staging", "none",
                    "--stage", "off", "--body-midline", "--shots", shots, *focus],
                   cwd=ROOT, timeout=180, check=True)


def standing_focus(file, digest):
    # The studio uses the box of the skinned mesh. Checking the depth
    # against that box catches four views shifted together along glTF Z.
    model = Export(file)
    assert sha256(model.blob).hexdigest() == digest and not model.channels
    points, _ = model.skin(0, 0.)
    return ((points.max(axis=0) + points.min(axis=0)) / 2.).tolist()


def views(folder, digest, height, depth=None, *, target=None):
    raw = (folder / "capture.json").read_bytes()
    record = check_views(folder, json.loads(raw), digest, height, depth, target=target)
    return record | {"sha256": sha256(raw).hexdigest()}


def check_views(folder, receipt, digest, height, depth=None, *, target=None):
    pngs, cameras, info = body_views(folder, receipt, digest, [(a, 0.) for a in ANGLES], SIZE, SCALE)
    centre, eye = cameras[0]
    # The hands can reach different distances on either side. With a lock
    # the target follows the sagittal plane, independent of that span.
    # Earlier captures aimed at the box centre and still have to match it.
    locked = "bodyMidline" in receipt["shots"][0]["shot"]
    for item in receipt["shots"]:
        shot = item["shot"]
        assert ("bodyMidline" in shot) == locked, "inconsistent midline lock"
        if locked:
            assert shot["bodyMidline"] is True, "invalid midline lock"
        assert shot.get("bodyFocusZM") == depth, "wrong requested focus depth"
    if locked:
        assert centre[0] == 0., "camera missed the midline"
    if depth is not None:
        assert centre[2] == depth, "camera missed the standing depth"
    if target is not None:
        expected = [0., *target[1:]] if locked else target
        assert math.dist(centre, expected) < 1e-6, "camera missed the standing centre"
    radius = math.dist(centre, eye)
    for focus, position in cameras.values():
        assert focus == centre and abs(math.dist(focus, position)-radius) < 1e-7
    assert all(abs(shot["result"]["height"]-height) < 1e-6 for shot in receipt["shots"])
    # In the focal plane this is one full vertical field of view in metres.
    # The offline comparison keeps pixels per metre fixed across the pair.
    field = 2. * radius * math.tan(math.radians(11.) / 2.)
    ground = .5 + centre[1] / field
    assert .5 < ground < 1. and ground - height/field > 0.
    return dict(images=pngs, cameras=cameras, field_m=field, ground=ground, midline=locked, **info)


def build(root, tables, captures, output, *, render=False, calipers=False, ages=AGES,
          basis=ROOT / "assets/body.fpsolid"):
    if not __debug__:
        raise RuntimeError("enable assertions for the growth study")
    refs, chart = read(tables), Chart(basis)
    if render:
        captures.mkdir(parents=True, exist_ok=False)
    poses = ("stand", "raised", "calipers") if calipers else ("stand", "raised")
    rows, incomplete = [], []
    for age in ages:
        for sex, label in (("female", "girl"), ("male", "boy")):
            row = measure(root, chart, age, sex, refs[age, sex])
            if "error" in row:
                if not row.get("arm_errors"):
                    raise ValueError(f"{age} {sex}: {row['error']}")
                incomplete.append((age, sex))
            assert row["pass_angles"], (age, sex, "edge over 60 degrees")
            records = {}
            standing = f"{label}-{age}-stand.glb"
            target = standing_focus(root / standing, row["files"][standing])
            for pose in poses:
                name = f"{label}-{age}-{pose}"
                folder, file = captures / name, root / (name + ".glb")
                # Bending the elbows changes the box centre in depth.
                # Hold the camera still when comparing the three poses.
                depth = records["stand"]["cameras"][0][0][2] if pose == "calipers" else None
                if render:
                    capture(file, folder, depth)
                records[pose] = views(folder, row["files"][file.name], row["person"]["height_m"],
                                      depth, target=target)
                assert records[pose]["cameras"] == records["stand"]["cameras"]
                assert records[pose]["midline"] == records["stand"]["midline"]
            row["views"] = records
            rows.append(row)
            print(json.dumps(dict(age=age, sex=sex, residual=row["residual"],
                                  arm_errors=row.get("arm_errors", {}),
                                  arm_axis_contacts=row["arm_axis_contacts"],
                                  upper_arm_area_m2=row["upper_arm_area_m2"],
                                  pose_weights=row["pose_weights"],
                                  pass_arm_axes=row["pass_arm_axes"],
                                  pass_surface_windows=row["pass_surface_windows"],
                                  receipts=[r["sha256"] for r in records.values()])), flush=True)
    baseline = rows[0]["views"]["stand"]
    assert len(rows) == len(ages)*2
    assert len({r["person"]["id"] for r in rows}) == len(rows)
    for row in rows:
        for shot in row["views"].values():
            check_renderer(baseline, shot)
    page = Path(__file__).with_suffix(".html").read_text(encoding="utf-8")
    marker = "__GROWTH_JSON__"
    assert page.count(marker) == 1
    data = json.dumps(rows, allow_nan=False, separators=(",", ":")).replace("<", "\\u003c")
    with output.open("x", encoding="utf-8") as out:
        out.write(page.replace(marker, data))
    print(json.dumps(dict(file=output.name, subjects=len(rows), views=len(rows)*len(poses)*len(ANGLES),
                          basis=chart.digest, runtime=baseline["runtime"],
                          renderer_sha256=baseline["renderer_sha256"],
                          incomplete=incomplete,
                          sha256=sha256(output.read_bytes()).hexdigest())))
    if incomplete:
        raise ValueError(f"saved diagnostic page {output.name} with missing arm readings for {incomplete}")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    for name in ("exports", "tables", "captures", "output"):
        parser.add_argument(name, type=Path)
    parser.add_argument("--render", action="store_true")
    parser.add_argument("--calipers", action="store_true", help="include the elbows-bent measurement pose")
    args = parser.parse_args()
    build(args.exports, args.tables, args.captures, args.output, render=args.render, calipers=args.calipers)
