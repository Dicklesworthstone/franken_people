"""Build the offline growth comparison from real GLBs and four-view captures.

python3 scripts/study_growth.py out/growth out/measurements out/views out/growth.html --render
Omit --render to verify and reuse an existing set of frames.
"""
import argparse
from hashlib import sha256
import json
import math
from pathlib import Path
import subprocess

from body_views import body_views
from check_juvenile import Chart, measure
from measure_growth import AGES, read


ROOT = Path(__file__).resolve().parents[1]
ANGLES = (0, 90, 180, -90)
SIZE = (610, 704)
SCALE = 1.18


def capture(model, folder):
    shots = ",".join(f"body:{a}:0:0:{SCALE}:11" for a in ANGLES)
    subprocess.run(["node", "scripts/studio.mjs", str(model.resolve()), "--capture",
                    str(folder.resolve()), "--width", str(SIZE[0]), "--height", str(SIZE[1]),
                    "--light", "window", "--preset", "studio", "--staging", "none",
                    "--stage", "off", "--shots", shots], cwd=ROOT, timeout=180, check=True)


def views(folder, digest, height):
    raw = (folder / "capture.json").read_bytes()
    return check_views(folder, json.loads(raw), digest, height) | {"sha256": sha256(raw).hexdigest()}


def check_views(folder, receipt, digest, height):
    pngs, cameras, info = body_views(folder, receipt, digest, [(a, 0.) for a in ANGLES], SIZE, SCALE)
    centre, eye = cameras[0]
    radius = math.dist(centre, eye)
    for focus, position in cameras.values():
        assert focus == centre and abs(math.dist(focus, position)-radius) < 1e-7
    assert all(abs(shot["result"]["height"]-height) < 1e-6 for shot in receipt["shots"])
    # In the focal plane this is one full vertical field of view in metres.
    # The offline comparison keeps pixels per metre fixed across the pair.
    field = 2. * radius * math.tan(math.radians(11.) / 2.)
    ground = .5 + centre[1] / field
    assert .5 < ground < 1. and ground - height/field > 0.
    return dict(images=pngs, cameras=cameras, field_m=field, ground=ground, **info)


def build(root, tables, captures, output, *, render=False, ages=AGES,
          basis=ROOT / "assets/body.fpsolid"):
    if not __debug__:
        raise RuntimeError("enable assertions for the growth study")
    refs, chart = read(tables), Chart(basis)
    if render:
        captures.mkdir(parents=True, exist_ok=False)
    rows = []
    for age in ages:
        for sex, label in (("female", "girl"), ("male", "boy")):
            row = measure(root, chart, age, sex, refs[age, sex])
            if "error" in row:
                raise ValueError(f"{age} {sex}: {row['error']}")
            assert row["pass_angles"], (age, sex, "edge over 60 degrees")
            records = {}
            for pose in ("stand", "raised"):
                name = f"{label}-{age}-{pose}"
                folder, file = captures / name, root / (name + ".glb")
                if render:
                    capture(file, folder)
                records[pose] = views(folder, row["files"][file.name], row["person"]["height_m"])
                assert records[pose]["cameras"] == records["stand"]["cameras"]
            row["views"] = records
            rows.append(row)
            print(json.dumps(dict(age=age, sex=sex, residual=row["residual"],
                                  receipts=[r["sha256"] for r in records.values()])), flush=True)
    baseline = rows[0]["views"]["stand"]
    assert len(rows) == len(ages)*2
    assert len({r["person"]["id"] for r in rows}) == len(rows)
    for row in rows:
        for shot in row["views"].values():
            assert shot["runtime"] == baseline["runtime"] and shot["lights"] == baseline["lights"]
    page = Path(__file__).with_suffix(".html").read_text(encoding="utf-8")
    marker = "__GROWTH_JSON__"
    assert page.count(marker) == 1
    data = json.dumps(rows, allow_nan=False, separators=(",", ":")).replace("<", "\\u003c")
    with output.open("x", encoding="utf-8") as out:
        out.write(page.replace(marker, data))
    print(json.dumps(dict(file=output.name, subjects=len(rows), views=len(rows)*2*len(ANGLES),
                          basis=chart.digest, runtime=baseline["runtime"],
                          sha256=sha256(output.read_bytes()).hexdigest())))


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    for name in ("exports", "tables", "captures", "output"):
        parser.add_argument(name, type=Path)
    parser.add_argument("--render", action="store_true")
    args = parser.parse_args()
    build(args.exports, args.tables, args.captures, args.output, render=args.render)
