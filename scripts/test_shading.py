"""Challenge the normal check on an exported short-deep-motion.glb."""
import json
from pathlib import Path
import sys

import numpy as np

from check_motion_surface import Export
from check_shading import check_outward, measure


def check(path):
    model = Export(path)
    frame = 30
    assert len(model.times) == 61 and model.times[frame] == 1.25
    base = measure(model, frame)
    check_outward(base)
    check_outward(measure(model, frame-1, .5))

    def reject(label, broken, reason, knees=True):
        try:
            check_outward(measure(broken, frame), knees)
        except AssertionError as error:
            assert reason in str(error), error
            print(json.dumps({"damage": label, "rejected": True}))
            return
        raise AssertionError("accepted " + label)

    # Erase only one side's sparse normal values. Preserve the position
    # correctives, joint rotations, morph weights and the opposite knee.
    mesh = model.doc["meshes"][0]
    draw, = mesh["primitives"]
    for side in ("L", "R"):
        blob = bytearray(model.blob)
        for name in ("Knee.", "Fold."):
            index = mesh["extras"]["targetNames"].index(name + side)
            sparse = model.doc["accessors"][draw["targets"][index]["NORMAL"]]["sparse"]
            values = sparse["values"]
            view = model.doc["bufferViews"][values["bufferView"]]
            start = model.start + view.get("byteOffset", 0) + values.get("byteOffset", 0)
            size = sparse["count"] * 12
            assert start + size <= len(blob)
            blob[start:start+size] = bytes(size)
        broken = Export(path, blob=blob)
        assert (broken.skin(frame, 0.)[0] == model.skin(frame, 0.)[0]).all()
        reject("unshaded bend " + side, broken, "lowerleg01." + side)

    broken = Export(path)
    del broken.doc["meshes"][0]["primitives"][0]["targets"][0]["NORMAL"]
    reject("position-only target", broken, "missing normal morph")
    broken = Export(path)
    broken.normals[0] = float("nan")
    reject("nonfinite normal", broken, "invalid normal")
    broken = Export(path)
    top = np.argmax(broken.vertices[:, 1])
    broken.normals[top] *= -1.
    check_outward(measure(broken, frame), knees=True)
    reject("reversed crown", broken, "surface", knees=False)


if __name__ == "__main__":
    if not __debug__:
        raise RuntimeError("enable assertions for shading checks")
    check(Path(sys.argv[1]))
