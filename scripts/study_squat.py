"""Make a standalone replay of two real 24 Hz squat GLBs.

Use the output of check_form_exports.cjs. With --render, capture the
61 keys and 60 interval midpoints using the native FrankenThreeD viewer.
Without it, read the existing capture directories and verify every shot.

python3 scripts/study_squat.py out/exports out/keys out/between out/squat.html --render
"""
import argparse
from base64 import b64encode
from hashlib import sha256
import json
import math
from pathlib import Path
import struct
import subprocess

from check_squat import measure, verify


ROOT = Path(__file__).resolve().parents[1]
# Stable normalized request IDs of the two named synthetic fits. A renamed
# GLB can have a valid hash and still give the wrong comparison.
EXAMPLES = {
    "adult": "fp1_76e3771db4169f696f80801dfa5a6330a0072af0942203cd4558eb3b9d004984",
    "child": "fp1_73a469ac9fbbeb5a556e178a2a5f6b28eefe409aa2a53a8ff39d1c0815f8f772",
}


def render(path, folder, angle, indices):
    shots = ",".join(f"body:{angle}:0:{i/48:.7f}:1.22:11" for i in indices)
    subprocess.run(["node", "scripts/studio.mjs", str(path.resolve()), "--capture",
                    str(folder.resolve()), "--width", "550", "--height", "624",
                    "--light", "window", "--preset", "studio", "--staging", "none",
                    "--stage", "off", "--shots", shots], cwd=ROOT, timeout=420, check=True)


def read_capture(folder, image_hash, angle, indices, trace):
    source = (folder / "capture.json").read_bytes()
    record = json.loads(source)
    return check_capture(folder, record, image_hash, angle, indices, trace) | {
        "sha256": sha256(source).hexdigest()
    }


def check_capture(folder, record, image_hash, angle, indices, trace):
    shots = record["shots"]
    assert record["hashes"]["/person"] == image_hash, "wrong GLB"
    assert not record["warnings"] and len(shots) == len(indices) == len(list(folder.glob("*.png")))
    assert record["viewport"] == {"width": 550, "height": 624}
    runtime = record["hashes"]["/runtime/f3d_runtime_bg.wasm"]
    assert len(runtime) == 64 and all(c in "0123456789abcdef" for c in runtime)
    assert angle in (0, 90)
    camera = None
    for j, (item, index) in enumerate(zip(shots, indices, strict=True)):
        name = f"{j:03d}-body.png"
        assert item["file"] == name, "wrong frame order"
        raw = (folder / name).read_bytes()
        assert sha256(raw).hexdigest() == item["sha256"], "changed image"
        assert raw[:8] == b"\x89PNG\r\n\x1a\n" and struct.unpack_from(">II", raw, 16) == (550, 624)
        shot, result = item["shot"], item["result"]
        expected = trace[index]["time_s"]
        assert abs(shot["time"]-expected) < 1e-6 and abs(result["time"]-expected) < 1e-6
        assert (shot["view"], shot["azimuth"], shot["elevation"], shot["roll"],
                shot["scale"], shot["fov"]) == ("body", angle, 0, 0, 1.22, 11)
        assert (result["view"], result["preset"], result["setup"]) == ("body", "studio", "window")
        assert result["requested"]["staging"] is None
        assert result["lights"] and result["lights"] == shots[0]["result"]["lights"]
        optics = result["optical"]
        assert optics["fov"] == 11 and optics["roll"] == 0
        pose = [optics["focus"], optics["position"]]
        # Check the executed camera independently of the requested shot.
        axis = [p-f for f, p in zip(*pose, strict=True)]
        length = math.hypot(*axis)
        direction = [1, 0, 0] if angle else [0, 0, 1]
        assert length > 0 and math.dist([v/length for v in axis], direction) < 1e-7
        if camera is None:
            camera = pose
        assert pose == camera, "camera moved during measurement"
        engine, executed = result["rust"], result["executed"]
        assert engine["initialized"] and engine["enabled"] and engine["wasmCalls"] > 0
        assert engine["implementationOwner"] == "rust-wasm-f3d-runtime"
        assert not result["errors"] and not executed["missing"]
        assert executed["draws"] == executed["skinnedMeshes"] == executed["deformedMeshes"] == 1
        assert executed["enhanced"]
        assert executed["environmentBytes"] > 0 and executed["shadowBytes"] == 0
        flags = executed["features"]
        assert all(not v["requested"] or v["ran"] for v in flags.values())
        assert {k for k, v in flags.items() if v["ran"]} == {"environment"}
        trace[index]["side" if angle else "front"] = b64encode(raw).decode("ascii")
    info = shots[0]["result"]
    return dict(runtime=runtime, camera=camera, lights=info["lights"],
                browser=record["version"], adapter=info["adapter"], frames=len(shots))


def study(root, keys, between, output, capture):
    study_data = {}
    for name, identity in EXAMPLES.items():
        path = root / f"{name}-squat-motion.glb"
        blob = path.read_bytes()
        size, = struct.unpack_from("<I", blob, 12)
        meta = json.loads(blob[20:20+size])["asset"]["extras"]
        assert meta["id"] == identity, "wrong synthetic example"
        assert meta["weights"] == "rigid_four_normalized"
        trace = []
        report = measure(path, blob, trace=trace)
        verify(report)
        assert len(trace) == 121 and all(abs(r["time_s"]-i/48) < 1e-6 for i, r in enumerate(trace))
        logs = {}
        for offset, source in enumerate((keys, between)):
            for angle in (0, 90):
                folder = source / f"{name}-{angle}"
                indices = range(offset, len(trace), 2)
                if capture:
                    render(path, folder, angle, indices)
                logs[f"{angle}-{offset}"] = read_capture(folder, report["sha256"], angle, indices, trace)
                assert logs[f"{angle}-0"]["camera"] == logs[f"{angle}-{offset}"]["camera"]
        front, side = (logs[key]["camera"] for key in ("0-0", "90-0"))
        assert front[0] == side[0] and abs(math.dist(*front)-math.dist(*side)) < 1e-7
        assert all("side" in r and "front" in r for r in trace)
        peak = max(trace, key=lambda r: r["sole_m"])
        print(json.dumps(dict(subject=name, source=report["sha256"], shots=len(trace)*2,
                              peak_s=peak["time_s"], peak_m=peak["sole_m"], captures=logs)), flush=True)
        study_data[name] = dict(frames=trace, report=report, logs=logs, basis=meta["shapeBasis"],
                                model=meta["model"], identity=identity)
    assert len({v["runtime"] for s in study_data.values() for v in s["logs"].values()}) == 1
    assert all(v["lights"] == study_data["adult"]["logs"]["0-0"]["lights"]
               for s in study_data.values() for v in s["logs"].values())
    assert len({(s["basis"], s["model"]) for s in study_data.values()}) == 1
    page = Path(__file__).with_suffix(".html").read_text(encoding="utf-8")
    marker = "__STUDY_JSON__"
    assert page.count(marker) == 1
    payload = json.dumps(study_data, allow_nan=False, separators=(",", ":")).replace("<", "\\u003c")
    with output.open("x", encoding="utf-8") as stream:
        stream.write(page.replace(marker, payload))
    print(json.dumps(dict(file=output.name, sha256=sha256(output.read_bytes()).hexdigest())))


if __name__ == "__main__":
    if not __debug__:
        raise SystemExit("enable assertions for capture verification")
    parser = argparse.ArgumentParser(description=__doc__)
    for key in ("exports", "keys", "midpoints", "output"):
        parser.add_argument(key, type=Path)
    parser.add_argument("--render", action="store_true")
    args = parser.parse_args()
    if args.render:
        args.keys.mkdir(parents=True)
        args.midpoints.mkdir(parents=True)
    study(args.exports, args.keys, args.midpoints, args.output, args.render)
