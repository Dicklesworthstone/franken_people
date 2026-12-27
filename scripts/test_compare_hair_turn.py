"""Analytic controls for compare_hair_turn. Exercise the same skinning code as the GLB reader."""
from copy import deepcopy
import unittest

import numpy as np

from check_hair_turn import Export
from check_hairline import Groom
from compare_hair_turn import compare


class Rig(Export):
    """Two body joints, two mesh nodes, then two independent rotating hair links."""

    def __init__(self):
        self.times = (np.arange(73) / 30).astype(np.float32)
        self.nodes = [dict(name="neck03", children=[1]), dict(name="head", children=[4, 5]),
                      {}, {}, dict(name="hair01.1"), dict(name="hair02.1")]
        self.joints = [0, 1]
        self.parents = [None, 0]
        self.binds = np.tile(np.eye(4), (2, 1, 1))
        self.channels = {(i, "rotation"): np.tile([0., 0., 0., 1.], (73, 1)) for i in [1, 4, 5]}
        self.doc = dict(animations=[dict(channels=list(self.channels))])
        self.targets = []
        self.vertices = np.zeros((3, 3))
        self.faces = np.array([[0, 1, 2]])
        self.indices = np.ones((3, 1), dtype=int)
        self.weights = np.ones((3, 1))


class TwoStrips(Groom):
    """A fixed strip followed by a strip with a 10 mm lever on the last row."""

    def __init__(self):
        self.model = Rig()
        self.style = "bob"
        self.meta = dict(id="fit", model="synthetic", shapeBasis="basis", portrait="synthetic",
                         playback=dict(fit_id="fit", basis_sha256="basis", model="synthetic",
                                       fps=30, duration_s=2.4, samples=73))
        self.origin = np.zeros(3)
        self.head = 1
        self.skin = dict(joints=[0, 1, 5, 4])
        self.bind = np.tile(np.eye(4), (4, 1, 1))
        self.links = [(i, 1, [0., 0., 0.], self.model.channels[i, "rotation"]) for i in [4, 5]]
        self.first = np.array([0, 4])
        self.stop = 8
        self.data = dict(POSITION=np.zeros((8, 3)),
                         JOINTS_0=np.tile([1, 0, 0, 0], (8, 1)).astype(np.uint8),
                         WEIGHTS_0=np.tile([65535, 0, 0, 0], (8, 1)).astype(np.uint16))
        self.data["POSITION"][-2:] = [[.009, 0., 0.], [.011, 0., 0.]]
        self.data["JOINTS_0"][-2:, 0] = 3


class ComparisonTests(unittest.TestCase):
    def setUp(self):
        self.a = TwoStrips()
        self.b = deepcopy(self.a)

    def test_a_bend_by_itself_preserves_the_controls(self):
        self.b.data["POSITION"][3, 0] += .001
        r = compare(self.a, self.b)
        self.assertTrue(r["passed"])
        self.assertEqual(r["rest_positions"], dict(changed=1, max_mm=1.))
        self.assertEqual(r["changed_links"], [])
        self.assertIsNone(r["tip_shift"])

    def test_one_key_uses_candidate_tips_and_the_palette_slot(self):
        self.b.model.channels[4, "rotation"][41] = [0., 0., 1., 0.]
        self.b.data["POSITION"][-2:, 0] *= 1.5
        r = compare(self.a, self.b)
        self.assertFalse(r["passed"])
        self.assertEqual(r["changed_links"], [dict(node=4, name="hair01.1", count=1, first_key=41)])
        shift = r["tip_shift"]
        self.assertEqual((shift["key"], shift["strip"], shift["keys"], shift["tips"]), (41, 1, 73, 1))
        self.assertAlmostEqual(shift["max_mm"], 30.)

    def test_opposite_quaternion_sign_changes_storage_but_not_tip_position(self):
        self.b.model.channels[4, "rotation"][2] *= -1
        r = compare(self.a, self.b)
        self.assertFalse(r["checks"]["rotations"])
        self.assertEqual(r["tip_shift"]["max_mm"], 0.)

    def test_removing_a_chain_is_not_a_change_to_the_body(self):
        b = self.b
        b.model.nodes[1]["children"] = [4]
        b.model.channels.pop((5, "rotation"))
        b.model.doc["animations"][0]["channels"].pop()
        b.skin["joints"] = [0, 1, 4]
        b.bind = b.bind[:3]
        b.links = b.links[:1]
        b.data["JOINTS_0"][-2:, 0] = 2
        r = compare(self.a, b)
        self.assertEqual((r["before"]["chains"], r["after"]["chains"]), (2, 1))
        self.assertFalse(r["passed"])
        self.assertFalse(r["checks"]["links"])
        self.assertIsNone(r["changed_links"])
        self.assertIsNone(r["tip_shift"])

    def test_another_binding_precludes_a_rotation_comparison(self):
        topology, slots, moved, joint, weights = [deepcopy(self.a) for _ in range(5)]
        topology.first = np.array([0])
        slots.skin["joints"] = [0, 1, 4, 5]
        moved.links[0][2][0] = .001
        moved.bind[3, 0, 3] = -.001
        joint.data["JOINTS_0"][-2:, 0] = 2
        weights.data["JOINTS_0"][-2:, 1] = 1
        weights.data["WEIGHTS_0"][-2:, :2] = [65534, 1]
        for field, b in [("topology", topology), ("links", slots), ("bind", moved),
                         ("JOINTS_0", joint), ("WEIGHTS_0", weights)]:
            with self.subTest(field=field):
                r = compare(self.a, b)
                self.assertFalse(r["checks"][field])
                self.assertIsNone(r["changed_links"])

    def test_body_motion_fit_and_clock_must_match(self):
        for expected, edit in [
                ("body motion", lambda g: g.model.channels[1, "rotation"][6].fill(.5)),
                ("body binding", lambda g: g.model.nodes[1].update(translation=[0., .1, 0.])),
                ("portrait", lambda g: g.meta.update(portrait="other")),
                ("30 Hz", lambda g: g.model.times.fill(0.))]:
            with self.subTest(expected=expected), self.assertRaisesRegex(ValueError, expected):
                b = deepcopy(self.a)
                edit(b)
                compare(self.a, b)

    def test_invalid_and_split_weights_are_refused(self):
        self.b.data["WEIGHTS_0"][0, 0] -= 1
        with self.assertRaisesRegex(ValueError, "invalid scalp binding"):
            compare(self.a, self.b)
        self.b = deepcopy(self.a)
        self.b.data["JOINTS_0"][-1, 0] = 2
        with self.assertRaisesRegex(ValueError, "split joint"):
            compare(self.a, self.b)


if __name__ == "__main__":
    unittest.main()
