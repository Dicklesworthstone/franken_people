"""Compare the compact and full GLB skin profiles against the same posed OBJ."""
import argparse
from copy import copy
from hashlib import sha256
from hmac import compare_digest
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


def check_artifact(path, artifact):
    if not compare_digest(artifact["sha256"], digest(path)):
        raise ValueError(f"CLI digest does not match {path.name}")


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


def projection(full):
    """Recover the four lanes from the full export and the named joint hierarchy."""
    import numpy as np

    assert full.groups == 3 and not full.weights[:, 9:].any()
    assert np.all(full.weights[:, 1:] <= full.weights[:, :-1]), "unordered influences"
    active = np.where(full.weights > 0, full.indices.astype(int), -1)
    ordered = np.sort(active, axis=1)
    assert not np.any((ordered[:, 1:] == ordered[:, :-1]) & (ordered[:, 1:] >= 0)), "duplicate joint"
    palette = full.transforms(0, 0.) @ full.binds
    base = []
    for j in full.joints:
        name = full.nodes[j]["name"].split(".")[0]
        fixed = name in {"upperleg02", "lowerleg02", "spine05", "spine06"}
        if fixed or (name.startswith("toe") and not name.endswith("-1")):
            parent = full.parents[j]
            assert full.nodes[j]["rotation"] == [0, 0, 0, 1], name
            assert np.abs(palette[j]-palette[parent]).max() < 2e-6, name
            base.append(base[parent])
        else:
            base.append(j)
    indices = full.indices[:, :4].copy()
    weights = full.weights[:, :4].copy()
    dropped = np.zeros(len(indices))
    # A row retained from the body pack contains exact multiples of 1/65535.
    # Adding two rounded floats can put them ahead of an equal single share.
    # Recover that grid only when every float round-trips and the row closes.
    units = np.rint(full.weights*65535.)
    authored = units/65535.
    packed = (units.sum(axis=1) == 65535) & np.all(authored.astype(np.float32) == full.weights, axis=1)
    for i in np.flatnonzero(full.weights[:, 4]):
        shares = {}
        source = authored[i] if packed[i] else full.weights[i]
        for joint, w in zip(full.indices[i], source, strict=True):
            if w:
                j = base[joint]
                shares[j] = shares.get(j, 0.) + w
        # The full stream preserves the native ordering of fitted shares
        # which were distinct before rounding to the same float32 value.
        if packed[i]:
            ranked = sorted(shares, key=lambda j: (-shares[j], j))
        else:
            ranked = sorted(shares, key=shares.get, reverse=True)
        dropped[i] = sum(shares[j] for j in ranked[4:])
        indices[i] = weights[i] = 0
        for k, j in enumerate(ranked[:4]):
            indices[i, k], weights[i, k] = j, shares[j]
    return indices, weights/weights.sum(axis=1, keepdims=True), dropped


def check_streams(a, b, data):
    import numpy as np

    assert a.groups == 1 and b.groups == 3 and len(a.times) == len(b.times) == 1
    for model, label in [(a, "rigid_four_normalized"), (b, "all_nine")]:
        source = model.doc["asset"]["extras"]
        assert source["weights"] == label and source["id"] == data["person"]["id"]
        assert source["shapeBasis"] == data["fit"]["basis_sha256"]
        assert source["model"] == data["fit"]["model"]
    assert a.nodes == b.nodes
    for field in ["vertices", "normals", "faces", "binds", "default", "targets"]:
        assert np.array_equal(getattr(a, field), getattr(b, field)), field
    assert np.array_equal(a.transforms(0, 0.), b.transforms(0, 0.))
    indices, ratios, dropped = projection(b)
    assert np.array_equal(a.indices, indices)
    assert np.abs(a.weights-ratios).max() <= np.finfo(np.float32).eps
    return dropped


def compare(directory, stem, data):
    from check_motion_surface import Export
    import numpy as np

    obj, compact, full = [directory/name for name, _ in exports(stem)]
    a, b = Export(compact), Export(full)
    dropped = check_streams(a, b, data)
    with obj.open() as lines:
        points = np.array([line.split()[1:4] for line in lines if line.startswith("v ")], dtype=float)
    reference = points[:, [0, 2, 1]]*[1., 1., -1.]
    assert reference.shape == a.vertices.shape == (data["fit"]["vertices"], 3)
    compact_delta = a.skin(0, 0.)[0]-reference
    full_delta = b.skin(0, 0.)[0]-reference
    # Reconstruct the previous projection from the same serialized source.
    top = copy(b)
    top.indices = b.indices[:, :4]
    retained = b.weights[:, :4]
    top.weights = retained/retained.sum(axis=1, keepdims=True)
    previous = np.linalg.norm(top.skin(0, 0.)[0]-reference, axis=1)
    distances = np.linalg.norm(compact_delta, axis=1)
    worst = int(distances.argmax())
    result = dict(case=stem, id=data["person"]["id"], model=data["fit"]["model"],
                  basis=data["fit"]["basis_sha256"], vertices=len(points),
                  overflow=int(np.count_nonzero(b.weights[:, 4])), top_four_max_m=float(previous.max()),
                  truncated=int(np.count_nonzero(dropped)), four_max_m=float(distances[worst]),
                  four_p95_m=float(np.percentile(distances, 95)), vertex=worst,
                  omitted_at_max=float(dropped[worst]),
                  nine_max_m=float(np.linalg.norm(full_delta, axis=1).max()))
    print(json.dumps(result, allow_nan=False), flush=True)
    # Match the per-coordinate reconstruction tolerance in tests/exchange.rs.
    assert np.abs(full_delta).max() < 2e-6, stem
    assert np.abs(compact_delta[dropped == 0]).max() < 2e-6, stem
    assert distances.max() < 0.0005, stem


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
                check_artifact(directory/file, data.pop("artifact"))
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
