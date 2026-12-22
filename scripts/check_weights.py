"""Compare the compact and full GLB skin profiles against the same posed OBJ."""
import argparse
from hashlib import sha256
import json
from pathlib import Path
import subprocess

from check_forms import PROFILES

ROOT = Path(__file__).resolve().parents[1]
DEEP = ROOT/"crates/franken-people/tests/deep-squat.json"


def cases():
    for name, subject in PROFILES.items():
        for pose, args in [("squat", ["--preset", "squat"]), ("deep", ["--pose-file", "deep.json"])]:
            yield name+"-"+pose, subject+args


def exports(stem):
    yield stem+".obj", []
    yield stem+".glb", []
    yield stem+"-all.glb", ["--full-weights"]


def digest(path):
    return sha256(path.read_bytes()).hexdigest()


def export(binary, directory):
    binary = binary.resolve(strict=True)
    directory.mkdir()
    deep = json.loads(DEEP.read_text())["keys"][1]["pose"]
    (directory/"deep.json").write_text(json.dumps(deep))
    print(json.dumps(dict(people=digest(binary), deep=digest(DEEP))), flush=True)
    with (directory/"runs.jsonl").open("x") as log:
        for stem, args in cases():
            for file, flags in exports(stem):
                argv = ["pose", *args, *flags, "-o", file, "--json"]
                run = subprocess.run([binary, *argv], cwd=directory, capture_output=True,
                                     text=True, stdin=subprocess.DEVNULL, timeout=90)
                print(json.dumps(dict(argv=argv, exit=run.returncode, stdout=run.stdout,
                                      stderr=run.stderr)), file=log, flush=True)
                run.check_returncode()
                if run.stderr or not json.loads(run.stdout)["ok"]:
                    raise ValueError(file)


def compare(directory, stem, data):
    from check_motion_surface import Export
    import numpy as np

    obj, compact, full = [directory/name for name, _ in exports(stem)]
    a, b = Export(compact), Export(full)
    assert a.groups == 1 and b.groups == 3 and len(a.times) == len(b.times) == 1
    for model, label in [(a, "top_four_normalized"), (b, "all_nine")]:
        source = model.doc["asset"]["extras"]
        assert source["weights"] == label and source["id"] == data["person"]["id"]
        assert source["shapeBasis"] == data["fit"]["basis_sha256"]
        assert source["model"] == data["fit"]["model"]
    for field in ["vertices", "faces", "binds", "default", "targets"]:
        assert np.array_equal(getattr(a, field), getattr(b, field)), field
    assert np.array_equal(a.transforms(0, 0.), b.transforms(0, 0.))
    assert np.array_equal(a.indices, b.indices[:, :4])
    assert not b.weights[:, 9:].any()
    # Allow float32 rounding when renormalizing the four retained shares.
    retained = b.weights[:, :4]
    ratios = retained/retained.sum(axis=1, keepdims=True)
    assert np.abs(a.weights-ratios).max() <= np.finfo(np.float32).eps
    dropped = b.weights[:, 4:].sum(axis=1)
    with obj.open() as lines:
        points = np.array([line.split()[1:4] for line in lines if line.startswith("v ")], dtype=float)
    reference = points[:, [0, 2, 1]]*[1., 1., -1.]
    assert reference.shape == a.vertices.shape == (data["fit"]["vertices"], 3)
    compact_delta = a.skin(0, 0.)[0]-reference
    full_delta = b.skin(0, 0.)[0]-reference
    distances = np.linalg.norm(compact_delta, axis=1)
    worst = int(distances.argmax())
    result = dict(case=stem, id=data["person"]["id"], model=data["fit"]["model"],
                  basis=data["fit"]["basis_sha256"], vertices=len(points),
                  truncated=int(np.count_nonzero(dropped)), four_max_m=float(distances[worst]),
                  four_p95_m=float(np.percentile(distances, 95)), vertex=worst,
                  omitted_at_max=float(dropped[worst]),
                  nine_max_m=float(np.linalg.norm(full_delta, axis=1).max()))
    print(json.dumps(result, allow_nan=False), flush=True)
    # Match the per-coordinate reconstruction tolerance in tests/exchange.rs.
    assert np.abs(full_delta).max() < 2e-6, stem
    assert np.abs(compact_delta[dropped == 0]).max() < 2e-6, stem


def check(directory):
    assert json.loads((directory/"deep.json").read_text()) == json.loads(DEEP.read_text())["keys"][1]["pose"]
    with (directory/"runs.jsonl").open() as log:
        for stem, args in cases():
            first = None
            for file, flags in exports(stem):
                row = json.loads(next(log))
                assert row["argv"] == ["pose", *args, *flags, "-o", file, "--json"]
                response = json.loads(row["stdout"])
                assert row["exit"] == 0 and not row["stderr"] and response["ok"]
                data = response["data"]
                assert data.pop("artifact")["sha256"] == digest(directory/file)
                if first is None:
                    first = data
                assert first == data, file
            compare(directory, stem, first)
        assert not log.read()


if __name__ == "__main__":
    if not __debug__:
        raise RuntimeError("Run with Python assertions enabled")
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("directory", type=Path)
    parser.add_argument("--export", type=Path, metavar="PEOPLE")
    options = parser.parse_args()
    if options.export:
        export(options.export, options.directory)
    else:
        check(options.directory)
