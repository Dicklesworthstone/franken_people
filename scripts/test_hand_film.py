"""Check a moving hand camera against the exported walk. See docs/growth-study.md."""
from copy import deepcopy
from hashlib import sha256
import json
import math
from pathlib import Path
import struct
import sys

import numpy as np

from body_views import renderer_sha256
from check_motion_surface import Export


KEYS = [(1., -12, 0, -5), (1.4, 9, -3, 6), (1.8, 0, 4, -3)]


def cameras(model):
    """Follow the left middle finger transform, including the root's travel."""
    joint, = [i for i, node in enumerate(model.nodes) if node.get("name") == "finger3-1.L"]
    points, _ = model.skin(0, 0.)
    height = float(np.ptp(points[:, 1]))
    distance = .174 * height * .5 * .95 / math.tan(math.radians(11/2))
    for frame in range(12):
        t = 1. + frame/15
        j = int(np.searchsorted(model.times, t, side="right")) - 1
        assert 0 <= j < len(model.times)-1, "walk does not cover the film"
        fraction = (t-model.times[j]) / (model.times[j+1]-model.times[j])
        focus = model.transforms(j, fraction)[joint, :3, 3]
        k, part = divmod(frame, 6)
        s = part / 6.
        weight = s*s*(3.-2.*s)
        _, azimuth, elevation, roll = (a+(b-a)*weight for a, b in zip(KEYS[k], KEYS[k+1]))
        u, v = math.radians(azimuth), math.radians(elevation)
        direction = np.array([math.sin(u)*math.cos(v), math.sin(v), math.cos(u)*math.cos(v)])
        yield t, height, focus, focus + distance*direction, roll


def check(record, expected, digest, images):
    assert record["hashes"]["/person"] == digest
    renderer = renderer_sha256(record["hashes"])
    assert not record["warnings"] and record["viewport"] == dict(width=672, height=624)
    film, shots = record["film"], record["shots"]
    assert (film["start"], film["end"], film["fps"], film["shutter"]) == (1., 1.8, 15, None)
    assert film["keys"] == [dict(view="hand", time=t, azimuth=a, elevation=e, roll=r,
                                 fov=11, scale=.95) for t, a, e, r in KEYS]
    assert film["count"] == len(shots) == len(images) == 12
    for i, (shot, camera) in enumerate(zip(shots, expected, strict=True)):
        t, height, focus, position, roll = camera
        name = f"{i:05d}.png"
        assert shot["file"] == name and shot["sha256"] == images[name]
        r = shot["result"]
        assert shot["shot"]["time"] == r["time"] == t and shot["shot"]["open"] == 0
        assert (r["view"], r["preset"], r["setup"]) == ("hand", "studio", "window")
        assert r["lights"] and r["lights"] == shots[0]["result"]["lights"]
        assert abs(r["height"] - height) < 1e-6
        optics = r["optical"]
        assert optics["fov"] == 11 and abs(optics["roll"]-roll) < 1e-10
        assert math.dist(optics["focus"], focus) < 1e-6
        assert math.dist(optics["position"], position) < 1e-6
        engine, ran = r["rust"], r["executed"]
        assert engine["initialized"] and engine["enabled"] and engine["wasmCalls"] > 0
        assert engine["implementationOwner"] == "rust-wasm-f3d-runtime"
        assert not r["errors"] and not ran["missing"] and r["requested"]["staging"] is None
        assert ran["draws"] == ran["skinnedMeshes"] == ran["deformedMeshes"] == 1
        assert ran["environmentBytes"] > 0 and ran["shadowBytes"] == 0
        for name in ("shadows", "environment", "scattering"):
            flag = ran["features"][name]
            assert flag["requested"] == flag["ran"] == (name == "environment")
    return renderer


def main(glb, folder):
    if not __debug__:
        raise RuntimeError("enable assertions for capture verification")
    model = Export(glb)
    digest = sha256(model.blob).hexdigest()
    expected = list(cameras(model))
    receipt = folder / "capture.json"
    try:
        record = json.loads(receipt.read_bytes())
    except (UnicodeError, json.JSONDecodeError) as error:
        raise SystemExit(f"Invalid {receipt} — {error}") from error
    images = {}
    for path in folder.glob("*.png"):
        raw = path.read_bytes()
        assert raw[:8] == b"\x89PNG\r\n\x1a\n" and struct.unpack_from(">II", raw, 16) == (672, 624)
        images[path.name] = sha256(raw).hexdigest()
    renderer = check(record, expected, digest, images)
    # Repeating the first camera or its roll once made plausible but false records.
    changes = [("optical", "focus"), ("optical", "position"), ("optical", "roll"),
               ("lights",), ("executed", "features", "environment", "ran"), ("time",)]
    for keys in changes:
        trial = deepcopy(record)
        after, first = (trial["shots"][i]["result"] for i in (3, 0))
        for key in keys[:-1]:
            after, first = after[key], first[key]
        field = keys[-1]
        after[field] = {"lights": [], "ran": False}.get(field, first[field])
        try:
            check(trial, expected, digest, images)
        except AssertionError:
            continue
        raise AssertionError("accepted altered " + ".".join(keys))
    print(json.dumps(dict(glb_sha256=digest, renderer_sha256=renderer, frames=len(images),
                          rejected=len(changes))))


if __name__ == "__main__":
    if len(sys.argv) != 3:
        raise SystemExit("Usage: python3 scripts/test_hand_film.py WALK.glb CAPTURE_DIR")
    main(*map(Path, sys.argv[1:]))
