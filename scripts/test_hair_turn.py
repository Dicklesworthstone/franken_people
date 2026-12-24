"""Analytic controls for the turn reader. Pass moving bob or ponytail GLBs to damage copies in memory."""
from hashlib import sha256
import json
from pathlib import Path
import sys
import unittest

import numpy as np

import check_hair_turn as turn


class HairTest(unittest.TestCase):
    def test_note_stays_with_a_retarget_and_changed_destination_is_refused(self):
        report = dict(fit_id="target", basis_sha256="basis", model="body", fps=30, duration_s=2.4,
                      samples=73, source=dict(fit_id="origin"), retargeted=True)
        meta = dict(id="target", shapeBasis="basis", model="body", playback=report, note="unverified")
        kept = turn.playback(meta, 73)
        self.assertEqual(kept["note"], "unverified")
        self.assertEqual(kept["playback"]["source"]["fit_id"], "origin")
        with self.assertRaisesRegex(ValueError, "clock"):
            turn.playback(meta, 72)
        with self.assertRaisesRegex(ValueError, "target"):
            turn.playback(dict(meta, id="origin"), 73)

    def test_non_contiguous_node_numbers_and_reordered_palette(self):
        # Nodes 1..3 can be mesh nodes, outside either joint list. Node
        # 5 follows node 4 but comes before it in the hair palette.
        points = np.array([[0., 1., 0.], [1., 2., 0.]])
        body = np.eye(4)[None]
        body[0, :3, 3] = [30., 40., 5.]
        half = np.sqrt(.5)
        links = [(4, 0, [1, 0, 0], [[0, 0, half, half]]), (5, 4, [3, 0, 0], [[0, 0, 0, 1]])]
        pose = turn.frame(body, links, [0, 5, 4], 0)
        j = np.array([[1, 2], [1, 0]])
        w = np.array([[.5, .5], [1., 0.]])
        np.testing.assert_allclose(turn.pose(points, j, w, pose), [[30, 41.5, 5], [29, 44, 5]])
        normals = np.array([[0., 1., 0.], [1., 0., 0.]])
        np.testing.assert_allclose(turn.pose(normals, j, w, pose, normals=True),
                                   [[-1, 0, 0], [0, 1, 0]], atol=1e-15)

    def test_separate_the_face_strips_and_refuse_a_broken_seam(self):
        sizes = [4, 5, *([6]*turn.LASHES)]
        quads = []
        first = 0
        for count in sizes:
            quads.extend([i, i+1, i+2, i+2, i+1, i+3] for i in range(first, first+2*count-2, 2))
            first += 2*count
        indices = np.array(quads)
        roots, end = turn.scalp(indices, first, 1)
        self.assertEqual((roots.tolist(), end), ([0], 8))
        with self.assertRaisesRegex(ValueError, "unexpected brows"):
            turn.scalp(indices, first, 2)
        indices[1, 0] = 1
        with self.assertRaisesRegex(ValueError, "broken hair"):
            turn.scalp(indices, first, 1)

    def test_clipping_and_depth_have_separate_counts(self):
        points = np.array([[0., 10, -2.], [1, 10, -1.5], [0, 10, -7], [0, -8, 0.]])
        skin = np.array([[0., 10, 0]])
        normal = np.array([[0., 0., 1.]])
        row = turn.clearance(points, skin, normal, 0.)
        self.assertEqual((row["point"], row["too_deep"], row["lowest_mm"]), (0, 1, -2.))
        self.assertEqual((row["observed"], row["below_neck"], row["beyond"]), (2, 1, 1))
        with self.assertRaisesRegex(ValueError, "no hair near"):
            turn.clearance(points[2:], skin, normal, 0.)

    def test_cluster_needs_the_actual_tie(self):
        starts = np.array([0, 2, 4])
        skin = np.array([[0., 2., 0.]])
        normal = np.array([[0., 0., 1.]])
        points = np.repeat([[0., 2., -.35], [1., 2., -20.], [2., 2., -20.]], 2, axis=0)
        args = points, starts, skin, normal
        tie = np.array([0., 2., -20.])
        tail = np.array([False, True, True])
        self.assertTrue(turn.roots_at_rest(*args, tie, tail)["passed"])
        self.assertFalse(turn.roots_at_rest(*args, tie, tail[::-1])["passed"])
        self.assertFalse(turn.roots_at_rest(*args)["passed"])
        self.assertFalse(turn.roots_at_rest(*args, np.array([0., 2., -40.]), tail)["passed"])
        # A distant point on the tangent plane is no evidence of attachment.
        points[2:] = [50., 2., 0.]
        self.assertFalse(turn.roots_at_rest(*args)["passed"])

    def test_band_follows_the_tail_and_cannot_swallow_a_scalp_root(self):
        first = np.array([0, 20, 60, 100, 174])
        joints = np.zeros((184, 4), np.uint8)
        joints[[27, 68], 1] = 107
        np.testing.assert_array_equal(turn.tail_starts(first, 184, joints, 107),
                                      [False, True, True, True, False])
        joints[68, 1] = 0
        with self.assertRaisesRegex(ValueError, "misplaced band"):
            turn.tail_starts(first, 184, joints, 107)

    def test_tail_station_count_must_agree_with_the_groom_revision(self):
        revised = {"groom": "frankenpeople.groom/2"}
        for rows, extras, wrong in [(20, {}, revised), (57, revised, {})]:
            first = np.cumsum([0, 20, 2*rows, 2*rows, 74])
            stop = first[-1] + 10
            joints = np.zeros((stop, 4), np.uint8)
            joints[first[1:3] + 7, 1] = 107
            args = first, stop, joints, 107
            np.testing.assert_array_equal(turn.tail_starts(*args, extras=extras),
                                          [False, True, True, True, False])
            with self.assertRaisesRegex(ValueError, "misplaced band"):
                turn.tail_starts(*args, extras=wrong)
            with self.assertRaisesRegex(ValueError, "unknown tail groom"):
                turn.tail_starts(*args, extras={"groom": "frankenpeople.groom/99"})
            shifted = first.copy()
            shifted[2] += 2
            with self.assertRaisesRegex(ValueError, "misplaced band"):
                turn.tail_starts(shifted, stop, joints, 107, extras=extras)


def damage(file):
    blob = file.read_bytes()
    before = sha256(blob).hexdigest()
    m = turn.Export(file, shared_meshes=("face", "pinna_L", "pinna_R"), blob=blob)
    hair, = [v for v in m.doc["meshes"] if v["name"] == "hair"]
    draw, = hair["primitives"]
    skin = m.doc["skins"][1]
    loose = skin["joints"][len(m.joints):]
    assert loose and turn.inspect(file, blob)["passed"], "use a passing loose-hair head turn"

    def view(data, index):
        accessor = m.doc["accessors"][index]
        buffer = m.doc["bufferViews"][accessor["bufferView"]]
        offset = m.start + buffer.get("byteOffset", 0) + accessor.get("byteOffset", 0)
        dtype = {5121: "u1", 5123: "<u2", 5125: "<u4", 5126: "<f4"}[accessor["componentType"]]
        shape = m.read(index).shape
        return np.frombuffer(data, dtype, int(np.prod(shape)), offset).reshape(shape)

    def check(label, data, reason):
        try:
            out = turn.inspect(file, bytes(data))
        except ValueError as err:
            assert isinstance(reason, str) and reason in str(err), (label, err)
        else:
            assert not out["passed"] and callable(reason) and reason(out), label
        print(json.dumps(dict(file=file.name, sha256=before, damage=label, rejected=True)), flush=True)

    attr = draw["attributes"]
    data = bytearray(blob)
    view(data, draw["indices"])[0, 0] = 1
    check("broken ribbon", data, "broken hair")
    data = bytearray(blob)
    view(data, attr["WEIGHTS_0"])[0] = 0
    check("unweighted root", data, "invalid hair weights")
    data = bytearray(blob)
    view(data, skin["inverseBindMatrices"])[len(m.joints), 12] += .02
    check("displaced hinge", data, "detached hair link")
    data = bytearray(blob)
    view(data, attr["POSITION"])[:2, 1] += 1.
    check("root away from scalp and tie", data, lambda out: not out["attachment"]["passed"])
    if m.doc["asset"]["extras"]["hair"] == "ponytail":
        data = bytearray(blob)
        pos = view(data, attr["POSITION"])
        first, stop = turn.scalp(m.read(draw["indices"]), len(pos), draw["extras"]["brows"])
        tail = turn.tail_starts(first, stop, m.read(attr["JOINTS_0"]), len(m.joints), extras=draw["extras"])
        start = first[tail][0]
        pos[:2] = pos[start:start+2]
        check("scalp root hidden in tail", data, lambda out: out["attachment"]["misplaced_starts"] == 1)
    data = bytearray(blob)
    crown = m.vertices[:, 1].argmax()
    view(data, attr["POSITION"])[5] = m.vertices[crown] - .002*m.normals[crown]
    check("vertex inside crown", data, lambda out: out["rows"][0]["too_deep"] and out["rows"][0]["point"] == 5)
    data = bytearray(blob)
    clip, = m.doc["animations"]
    for channel in clip["channels"]:
        if channel["target"]["node"] in loose:
            view(data, clip["samplers"][channel["sampler"]]["output"])[:] = [0, 0, 0, 1]
    check("hair rigid throughout turn", data, lambda out: out["swing_mm"] < out["required_over_mm"])
    assert sha256(file.read_bytes()).hexdigest() == before


if __name__ == "__main__":
    if not __debug__:
        raise SystemExit("enable assertions for the damage tests")
    if len(sys.argv) > 1 and sys.argv[1].endswith(".glb"):
        for path in sys.argv[1:]:
            damage(Path(path))
    else:
        unittest.main()
