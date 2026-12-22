"""Reject damaged copies of a real front camera keyframe receipt, in memory.

python3 scripts/test_capture_squat.py out/keys/adult-0
"""
import json
from pathlib import Path
import sys

from body_views import check_renderer
from study_squat import check_capture


def exercise(folder):
    source = (folder / "capture.json").read_bytes()
    glb = json.loads(source)["hashes"]["/person"]

    def replay(receipt):
        trace = [{"time_s": i/48} for i in range(121)]
        log = check_capture(folder, receipt, glb, 0, range(0, 121, 2), trace)
        assert all(("front" in row) == (i % 2 == 0) for i, row in enumerate(trace))
        return log

    original = replay(json.loads(source))
    # Alter a single field at a time. Include the executed state of the camera
    # and renderer, which can differ from what the command line requested.
    cases = [
        (("hashes", "/person"), "0"*64),
        (("hashes", "/studio.mjs"), "0"*64),
        (("hashes", "/runtime/f3d_runtime_bg.wasm"), "0"*64),
        (("warnings",), ["draw failed"]),
        (("viewport", "height"), 623),
        (("shots", 1, "file"), "000-body.png"),
        (("shots", 1, "sha256"), "0"*64),
        (("shots", 1, "shot", "time"), 0.0),
        (("shots", 1, "shot", "azimuth"), 90),
        (("shots", 1, "shot", "fov"), 20),
    ]
    for keys, value in [
        (("time",), 0.0),
        (("optical", "position", 0), 1.0),
        (("optical", "position", 2), 50.0),
        (("setup",), "overcast"),
        (("lights", 0, 1), 0.0),
        (("rust", "enabled"), False),
        (("rust", "implementationOwner"), "different-runtime"),
        (("rust", "wasmCalls"), 0),
        (("errors",), ["missing data"]),
        (("executed", "missing"), ["environment"]),
        (("executed", "deformedMeshes"), 0),
        (("executed", "features", "environment", "ran"), False),
        (("executed", "features", "shadows", "ran"), True),
    ]:
        cases.append((("shots", 1, "result", *keys), value))
    for keys, value in cases:
        receipt = json.loads(source)
        entry = receipt
        for key in keys[:-1]:
            entry = entry[key]
        assert entry[keys[-1]] != value
        entry[keys[-1]] = value
        try:
            check_renderer(original, replay(receipt))
        except (AssertionError, ValueError):
            print(json.dumps({"rejected": keys}))
            continue
        raise AssertionError(f"accepted altered {keys}")
    assert (folder / "capture.json").read_bytes() == source
    print(json.dumps({"original": glb, "rejected_count": len(cases)}))


if __name__ == "__main__":
    if not __debug__ or len(sys.argv) != 2:
        raise SystemExit("supply adult-0 keyframe directory, with assertions enabled")
    exercise(Path(sys.argv[1]))
