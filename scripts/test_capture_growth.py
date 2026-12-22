"""Verify a real growth photograph set and reject changes to its camera records.

python3 scripts/test_capture_growth.py out/growth out/views
"""
import json
from hashlib import sha256
from pathlib import Path
import sys

from study_growth import check_views, views


def check(models, root):
    name = "girl-5-stand"
    folder = root / name
    path = folder / "capture.json"
    raw = path.read_bytes()
    digest = sha256((models / (name + ".glb")).read_bytes()).hexdigest()
    height = 1.10
    example = views(folder, digest, height)
    assert example["frames"] == 4 and len(example["images"]) == 4
    assert abs(example["field_m"] - height*1.13*1.18) < 1e-6
    assert abs(example["ground"] - (.5 + .5/(1.13*1.18))) < 1e-6

    def reject(label, record, model=digest, h=height):
        try:
            check_views(folder, record, model, h)
        except (AssertionError, ValueError):
            print(json.dumps(dict(rejected=label)))
            return
        raise AssertionError("accepted " + label)

    other = sha256((models / "girl-5-raised.glb").read_bytes()).hexdigest()
    assert other != digest
    reject("wrong pose", json.loads(raw), other)
    reject("wrong stature", json.loads(raw), h=1.28)
    changed = json.loads(raw)
    changed["shots"].pop()
    reject("lost camera", changed)
    for i, row in enumerate(json.loads(raw)["shots"]):
        changed = json.loads(raw)
        following = changed["shots"][(i+1) % 4]
        changed["shots"][i]["result"]["optical"] = following["result"]["optical"]
        reject("camera swap " + str(row["shot"]["azimuth"]), changed)

    # Change every camera in concert. Merely checking that the four views
    # share one scale or look in the requested directions would miss this.
    for kind in ("zoom", "raised floor", "off axis", "moved target", "scaled subject"):
        changed = json.loads(raw)
        for i, row in enumerate(changed["shots"]):
            camera = row["result"]["optical"]
            offset = 0.04
            if kind == "zoom":
                camera["position"] = [t + 1.1*(p-t) for t, p in
                                      zip(camera["focus"], camera["position"], strict=True)]
            elif kind == "scaled subject":
                row["result"]["height"] *= 1.2
            elif kind != "moved target" or i == 1:
                axis = {"raised floor": 1, "off axis": 0, "moved target": 2}[kind]
                camera["position"][axis] += offset
                camera["focus"][axis] += offset
        reject(kind, changed)
    assert path.read_bytes() == raw and views(folder, digest, height) == example
    print(json.dumps(dict(unaltered=digest, receipt=example["sha256"])))


if __name__ == "__main__":
    if not __debug__ or len(sys.argv) != 3:
        raise SystemExit("supply the growth and capture directories with assertions enabled")
    check(*map(Path, sys.argv[1:]))
