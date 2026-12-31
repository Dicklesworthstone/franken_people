"""Small controls for check_arm_fit, including a compressed-bone false pass."""
import json
import struct
import unittest

import numpy as np

from check_arm_fit import GRID, arm_faces, breadth, distal, section, stations
from check_face import Fault


ZERO = np.zeros(3)
UP = np.array([0., 0.32, 0.])
ENDS = np.array([[-0.028, 0., 0.], [0.028, 0., 0.]])


def walls(left=-0.031, right=0.031):
    # The axis through the joint lands exactly on an edge of each wall.
    ring = [(left, -0.04), (left, 0.04), (right, 0.04), (right, -0.04)]
    points = np.array([[x, y, z] for y in (-0.25, 0.25) for x, z in ring])
    faces = []
    for i in range(4):
        j = (i+1) % 4
        faces.extend([(i, j, 4+j), (i, 4+j, 4+i)])
    return points[faces]


class Elbow(unittest.TestCase):
    def test_grid_includes_thin_and_broad_adults(self):
        self.assertEqual(len(GRID), 30)
        self.assertIn("28y woman 175cm 50kg", GRID.values())
        self.assertIn("39y man 190cm 135kg", GRID.values())

    def test_only_the_first_exit_counts(self):
        around = np.vstack((walls(-0.09, 0.09), walls()))
        row = breadth(around, ENDS, ENDS, UP, ZERO)
        self.assertTrue(row["passed"])
        self.assertAlmostEqual(row["extra_mm"], 6.)
        np.testing.assert_allclose(row["mid_arm_mm"], [62., 80.])
        np.testing.assert_allclose(row["cover_mm"], [3., 3.])

    def test_compressed_bone_cannot_supply_its_own_reference(self):
        compressed = ENDS * 0.85
        row = breadth(walls(-0.026, 0.026), ENDS, compressed, UP, ZERO)
        self.assertGreater(row["elbow_mm"] - row["fitted_humerus_mm"], 4.)
        self.assertAlmostEqual(row["extra_mm"], -4.)
        self.assertFalse(row["passed"])
        self.assertFalse(breadth(walls(), ENDS, compressed, UP, ZERO)["passed"])

    def test_one_exposed_tip_fails_even_when_total_width_passes(self):
        row = breadth(walls(-0.026, 0.04), ENDS, ENDS, UP, ZERO)
        self.assertGreater(row["extra_mm"], 4.)
        self.assertFalse(row["passed"])

    def test_incomplete_or_degenerate_geometry(self):
        with self.assertRaisesRegex(Fault, "incomplete section"):
            section(walls()[2:], ZERO, [1., 0., 0.])
        with self.assertRaisesRegex(Fault, "invalid section axis"):
            breadth(walls(), ENDS, ENDS, ZERO, ZERO)
        with self.assertRaisesRegex(Fault, "incomplete distal bone"):
            breadth(walls(), ENDS + [1., 0., 0.], ENDS, UP, ZERO)
        with self.assertRaisesRegex(Fault, "invalid section mesh"):
            section(np.full((1, 3, 3), np.nan), ZERO, [1., 0., 0.])

    def test_unpressed_ends_follow_the_shaft_not_the_envelope(self):
        tip = np.array([0.04, 0.1, 0.03])
        # Positive quarter turn around z, with a different bone scale.
        source = np.vstack((ENDS, UP))
        placed = np.tile(tip, (3, 1))
        expected = tip + np.array([[0., -0.014, 0.], [0., 0.014, 0.]])
        free, actual = distal(source, placed, (UP, ZERO), (tip+[-0.3, 0., 0.], tip), 0.5)
        np.testing.assert_allclose(free, expected)
        np.testing.assert_array_equal(actual, placed[:2])
        with self.assertRaisesRegex(Fault, "reversed"):
            distal(source, placed, (UP, ZERO), (-UP, ZERO), 1.)
        with self.assertRaisesRegex(Fault, "correspondence"):
            distal(source, placed[1:], (UP, ZERO), (UP, ZERO), 1.)

    def test_torso_and_other_arm_do_not_count(self):
        joints = ["root"] + [x+".L" for x in
                             ("upperarm01", "upperarm02", "lowerarm01", "lowerarm02", "wrist")]
        links = np.array([[1, 2, 0, 0], [2, 3, 0, 0], [3, 4, 0, 0], [0, 1, 0, 0]])
        shares = np.tile([0.6, 0.4, 0., 0.], (4, 1))

        class Fixture:
            def table(self, key):
                return (links, shares)[key]

        draw = {"attributes": {"JOINTS_0": 0, "WEIGHTS_0": 1}}
        faces = np.array([[0, 1, 2], [0, 1, 3]])
        def read():
            return arm_faces(Fixture(), draw, joints, "L", 4, faces)

        np.testing.assert_array_equal(read(), faces[:1])
        shares[0, 0] = 0.
        with self.assertRaisesRegex(Fault, "weights"):
            read()

    def test_basis_units_axes_and_ambiguous_stations(self):
        def pack(rows):
            data = json.dumps({"joints": rows}).encode()
            return b"SCLBODY4"+struct.pack("<I", len(data))+data

        j = ["example", None, [10., 20., 30.], None]
        np.testing.assert_allclose(stations(pack([j]))["example"], [0.01, 0.03, -0.02])
        with self.assertRaisesRegex(Fault, "duplicate"):
            stations(pack([j, j]))
        with self.assertRaisesRegex(Fault, "unknown body"):
            stations(b"")


if __name__ == "__main__":
    unittest.main()
