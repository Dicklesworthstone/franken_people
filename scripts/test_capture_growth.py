"""Verify real growth captures and reject changes to their camera records.

python3 scripts/test_capture_growth.py out/growth out/views
"""
import json
from hashlib import sha256
from pathlib import Path
import sys

from body_views import check_renderer
from study_growth import check_views, standing_focus, views


def check(models, root, pose="stand", depth=None):
    name = "girl-5-" + pose
    folder = root / name
    path = folder / "capture.json"
    raw = path.read_bytes()
    digest = sha256((models / (name + ".glb")).read_bytes()).hexdigest()
    height = 1.10
    standing = models / "girl-5-stand.glb"
    target = standing_focus(standing, sha256(standing.read_bytes()).hexdigest())
    example = views(folder, digest, height, depth, target=target)
    assert example["frames"] == 4 and len(example["images"]) == 4
    assert abs(example["field_m"] - height*1.13*1.18) < 1e-6
    assert abs(example["ground"] - (.5 + .5/(1.13*1.18))) < 1e-6

    def reject(label, record, model=digest, h=height):
        try:
            actual = check_views(folder, record, model, h, depth, target=target)
            check_renderer(example, actual)
        except (AssertionError, ValueError):
            print(json.dumps(dict(pose=pose, rejected=label)))
            return
        raise AssertionError("accepted " + label)

    other_pose = "stand" if pose == "raised" else "raised"
    other = sha256((models / f"girl-5-{other_pose}.glb").read_bytes()).hexdigest()
    assert other != digest
    reject("wrong pose", json.loads(raw), other)
    reject("wrong stature", json.loads(raw), h=1.28)
    # A renderer module changed between real captures while the Wasm stayed
    # identical. Reordering the requests alone must leave the comparison valid.
    changed = json.loads(raw)
    changed["hashes"] = dict(reversed(changed["hashes"].items()))
    assert check_views(folder, changed, digest, height, depth, target=target) == {
        key: value for key, value in example.items() if key != "sha256"
    }
    changed = json.loads(raw)
    changed["hashes"]["/ingest/three_node_scene_capture.mjs"] = sha256(b"other module").hexdigest()
    reject("changed module with same Wasm", changed)
    changed = json.loads(raw)
    changed["hashes"].pop("/scene.mjs")
    reject("missing scene", changed)
    changed = json.loads(raw)
    changed["hashes"]["/runtime/f3d_runtime.js"] = "g"*64
    reject("invalid runtime script digest", changed)
    changed = json.loads(raw)
    for item in changed["shots"]:
        item["result"]["lights"][0][1] += 1
    reject("lighting changed for every view", changed)
    changed = json.loads(raw)
    changed["shots"].pop()
    reject("lost camera", changed)
    changed = json.loads(raw)
    if example["midline"]:
        changed["shots"][1]["shot"].pop("bodyMidline")
    else:
        changed["shots"][1]["shot"]["bodyMidline"] = True
    reject("inconsistent midline lock", changed)
    changed = json.loads(raw)
    for item in changed["shots"]:
        item["shot"]["bodyMidline"] = False
    reject("invalid midline lock", changed)
    if example["midline"]:
        changed = json.loads(raw)
        for item in changed["shots"]:
            for field in ("focus", "position"):
                item["result"]["optical"][field][0] += 5e-7
        reject("submicrometre drift from midline", changed)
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
    # Move the entire rig, preserving the four axes, common centre,
    # framing, radius and scale. It must still match standing.
    changed = json.loads(raw)
    for item in changed["shots"]:
        for field in ("focus", "position"):
            item["result"]["optical"][field][2] += .03
    reject("executed depth", changed)
    if depth is not None:
        changed = json.loads(raw)
        changed["shots"][0]["shot"].pop("bodyFocusZM")
        reject("missing depth", changed)
        changed = json.loads(raw)
        for item in changed["shots"]:
            item["shot"]["bodyFocusZM"] += .03
        reject("requested depth", changed)
    assert path.read_bytes() == raw and views(folder, digest, height, depth, target=target) == example
    print(json.dumps(dict(unaltered=digest, receipt=example["sha256"])))
    return example["cameras"]


if __name__ == "__main__":
    if not __debug__ or len(sys.argv) != 3:
        raise SystemExit("supply the growth and capture directories with assertions enabled")
    models, root = map(Path, sys.argv[1:])
    standing = check(models, root)
    assert check(models, root, "raised") == standing
    if (root / "girl-5-calipers").exists():
        assert check(models, root, "calipers", standing[0][0][2]) == standing
