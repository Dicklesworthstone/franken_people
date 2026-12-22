"""Validate original body captures before displaying measurements next to them."""
from base64 import b64encode
from hashlib import sha256
import json
import math
import re
import struct


def renderer_sha256(hashes):
    """Identify everything served to the studio except the GLB under test."""
    resources = {route: digest for route, digest in hashes.items() if route != "/person"}
    required = {"/", "/scene.mjs", "/studio.mjs", "/ingest/three_renderer.mjs",
                "/runtime/f3d_runtime.js", "/runtime/f3d_runtime_bg.wasm"}
    assert required <= resources.keys(), "incomplete renderer hashes"
    for route, digest in resources.items():
        assert isinstance(digest, str) and re.fullmatch("[0-9a-f]{64}", digest), route
    # Module requests can arrive in different orders, even on one machine.
    payload = json.dumps(resources, sort_keys=True, separators=(",", ":"))
    return sha256(payload.encode("ascii")).hexdigest()


def check_renderer(reference, capture):
    assert capture["renderer_sha256"] == reference["renderer_sha256"], "renderer files changed"
    assert capture["lights"] == reference["lights"], "lights changed"


def body_views(folder, record, image_hash, samples, size, scale):
    if not __debug__:
        raise RuntimeError("enable assertions for capture verification")
    shots = record["shots"]
    assert record["hashes"]["/person"] == image_hash, "wrong GLB"
    assert not record["warnings"] and len(shots) == len(samples) == len(list(folder.glob("*.png")))
    assert record["viewport"] == {"width": size[0], "height": size[1]}
    renderer = renderer_sha256(record["hashes"])
    runtime = record["hashes"]["/runtime/f3d_runtime_bg.wasm"]
    cameras, images = {}, []
    for j, (item, (angle, expected)) in enumerate(zip(shots, samples, strict=True)):
        name = f"{j:03d}-body.png"
        assert item["file"] == name, "wrong frame order"
        raw = (folder / name).read_bytes()
        assert sha256(raw).hexdigest() == item["sha256"], "changed image"
        assert raw[:8] == b"\x89PNG\r\n\x1a\n" and struct.unpack_from(">II", raw, 16) == size
        shot, result = item["shot"], item["result"]
        assert abs(shot["time"]-expected) < 1e-6 and abs(result["time"]-expected) < 1e-6
        assert (shot["view"], shot["azimuth"], shot["elevation"], shot["roll"],
                shot["scale"], shot["fov"]) == ("body", angle, 0, 0, scale, 11)
        assert (result["view"], result["preset"], result["setup"]) == ("body", "studio", "window")
        assert result["requested"]["staging"] is None
        assert result["lights"] and result["lights"] == shots[0]["result"]["lights"]
        optics = result["optical"]
        assert optics["fov"] == 11 and optics["roll"] == 0
        pose = [optics["focus"], optics["position"]]
        # Check the executed camera independently of the requested shot.
        axis = [p-f for f, p in zip(*pose, strict=True)]
        length = math.hypot(*axis)
        assert angle in (0, 90, 180, -90)
        radians = math.radians(angle)
        direction = [math.sin(radians), 0., math.cos(radians)]
        assert length > 0 and math.dist([v/length for v in axis], direction) < 1e-7
        # A valid direction alone permits a zoom or a translated target.
        # These two studies use the static body preset in web/studio.mjs.
        height = result["height"]
        assert math.isfinite(height) and height > 0.
        assert abs(pose[0][0]) < 1e-6 and abs(pose[0][1] - .5*height) < 1e-6, "off-centre body"
        field = 2. * length * math.tan(math.radians(optics["fov"])/2.)
        assert abs(field - 1.13*height*scale) < 1e-6, "wrong camera distance"
        assert pose == cameras.setdefault(angle, pose), "camera moved during measurement"
        engine, executed = result["rust"], result["executed"]
        assert engine["initialized"] and engine["enabled"] and engine["wasmCalls"] > 0
        if engine.get("implementationOwner") != "rust-wasm-f3d-runtime":
            raise ValueError("unexpected renderer implementation")
        assert not result["errors"] and not executed["missing"]
        assert executed["draws"] == executed["skinnedMeshes"] == executed["deformedMeshes"] == 1
        assert executed["enhanced"]
        assert executed["environmentBytes"] > 0 and executed["shadowBytes"] == 0
        flags = executed["features"]
        assert all(not v["requested"] or v["ran"] for v in flags.values())
        assert {k for k, v in flags.items() if v["ran"]} == {"environment"}
        images.append(b64encode(raw).decode("ascii"))
    info = shots[0]["result"]
    return images, cameras, dict(runtime=runtime, renderer_sha256=renderer, lights=info["lights"],
                                 browser=record["version"], adapter=info["adapter"],
                                 frames=len(shots))
