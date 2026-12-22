"""Challenge the four-lane comparison with altered copies of real decoded exports."""
from copy import copy, deepcopy
import json
from pathlib import Path
import sys

import numpy as np

from check_motion_surface import Export
from check_weights import check_artifact, check_streams


def check(directory):
    stem = "muscular-deep"
    files = [directory/(stem+suffix) for suffix in (".glb", "-all.glb")]
    a, b = map(Export, files)
    reports = {}
    for line in (directory/"runs.jsonl").read_text().splitlines():
        row = json.loads(line)
        name = row["argv"][row["argv"].index("-o")+1]
        reports[name] = json.loads(row["stdout"])["data"]
    for file in files:
        check_artifact(file, reports[file.name]["artifact"])
    data = reports[files[0].name]
    check_streams(a, b, data)

    def reject(label, compact, full):
        try:
            check_streams(compact, full, data)
        except AssertionError:
            print(json.dumps({"damage": label, "rejected": True}))
            return
        raise AssertionError("accepted "+label)

    # Keep sums and ranges valid. A checker that only inspects those would
    # miss both the old projection and a weight moved to another toe pivot.
    damaged = copy(a)
    damaged.indices = b.indices[:, :4]
    retained = b.weights[:, :4]
    damaged.weights = retained/retained.sum(axis=1, keepdims=True)
    reject("raw four", damaged, b)
    damaged = copy(a)
    damaged.indices = a.indices.copy()
    toe = np.flatnonzero((b.weights[:, 4] > 0) & (a.indices == 7).any(axis=1))[0]
    damaged.indices[toe, a.indices[toe] == 7] = 12
    reject("different toe", damaged, b)
    # A genuine 16-bit tie after folding toe segments must still respect
    # the joint ID ordering, even when adding the GLB floats breaks the tie.
    units = np.rint(b.weights*65535.)
    tied = np.flatnonzero((units[:, 2] == units[:, 3]+units[:, 4]) &
                          (b.weights[:, 2] < b.weights[:, 3]+b.weights[:, 4]) &
                          (a.weights[:, 1] == a.weights[:, 2]) & (a.weights[:, 2] > 0))[0]
    damaged = copy(a)
    damaged.indices = a.indices.copy()
    damaged.indices[tied, [1, 2]] = a.indices[tied, [2, 1]]
    reject("reversed folded tie", damaged, b)
    # Fitted shares can round to the same float32 at the cutoff. The full
    # stream records which of the two unmerged joints came first.
    tied = np.flatnonzero((b.weights[:, 5] == b.weights[:, 6]) & (b.weights[:, 6] > 0) &
                          (b.indices[:, 5] > b.indices[:, 6]) &
                          (a.indices[:, 3] == b.indices[:, 5]))[0]
    damaged = copy(a)
    damaged.indices = a.indices.copy()
    damaged.indices[tied, 3] = b.indices[tied, 6]
    reject("wrong joint at rounded cutoff", damaged, b)
    damaged = copy(a)
    damaged.weights = a.weights.copy()
    row = np.flatnonzero((a.weights[:, 1] > 0.05) & (a.weights[:, 0] > 0.65))[0]
    damaged.weights[row, :2] += [-0.02, 0.02]
    reject("redistributed shares", damaged, b)
    damaged = copy(a)
    damaged.doc = deepcopy(a.doc)
    damaged.doc["asset"]["extras"]["shapeBasis"] = "0"*64
    reject("different basis", damaged, b)
    damaged = copy(b)
    damaged.binds = b.binds.copy()
    damaged.binds[44, 1, 3] += 0.01
    reject("different inverse bind", a, damaged)
    damaged = copy(b)
    damaged.weights = b.weights.copy()
    damaged.weights[row, [0, 9]] += [-0.01, 0.01]
    reject("tenth influence", a, damaged)
    damaged = copy(b)
    damaged.indices = b.indices.copy()
    damaged.indices[row, 1] = damaged.indices[row, 0]
    reject("duplicate joint", a, damaged)
    damaged = copy(b)
    damaged.weights = b.weights.copy()
    damaged.weights[row, [0, 1]] = damaged.weights[row, [1, 0]]
    reject("unordered source", a, damaged)
    left, right = copy(a), copy(b)
    left.nodes = right.nodes = deepcopy(b.nodes)
    left.nodes[45]["rotation"] = [0., 1., 0., 0.]
    reject("new motion inside rigid span", left, right)
    check_streams(a, b, data)
    print(json.dumps({"case": stem, "unaltered": True}))


if __name__ == "__main__":
    if not __debug__:
        raise RuntimeError("Run with Python assertions enabled")
    check(Path(sys.argv[1]))
