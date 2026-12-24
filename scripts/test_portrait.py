"""Synthetic controls for the lid pockets and tear lines, run in Blender."""
from pathlib import Path
import sys
import unittest

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
from check_portrait import lid_pairs, wet_samples


class Lids(unittest.TestCase):
    def setUp(self):
        self.eyes = np.array([[32.1, 0., 0.], [-32.1, 0., 0.]])
        # Two shelves intersect behind an opaque front sheet. A second
        # socket and a point on the forehead check the spatial bounds.
        sheet = np.array([[-3., -2., 10.], [3., -2., 10.], [0., 3., 10.]])
        through = np.array([[0., -1., 9.], [0., -1., 11.], [0., 2., 10.]])
        self.points = np.vstack([self.eyes[0]+p for p in (sheet, through, sheet+[0, 0, 3])] +
                                [sheet+self.eyes[1], sheet+[0, 40, 0]])
        self.faces = np.arange(len(self.points)).reshape(-1, 3)

    def test_hidden_crossing_under_both_sides_and_scales(self):
        for scale in (.00092, .00112):
            for direction in (-1, 1):
                points = self.points * [direction, 1, 1] * scale + [1., 1.75, -.02]
                eyes = self.eyes * scale + [1., 1.75, -.02]
                count, pairs = lid_pairs(points, self.faces, eyes)
                self.assertEqual(count, 4)
                self.assertEqual(pairs, [[0, 1]])

    def test_visible_sheet_and_adjacent_triangles_are_clear(self):
        self.points[3:6, 2] -= 3.
        self.points = np.vstack([self.points, self.eyes[0]+[0., -4., 10.]])
        faces = np.vstack([self.faces, [1, 0, len(self.points)-1]])
        self.assertEqual(lid_pairs(self.points, faces, self.eyes), (5, []))

    def test_missing_socket_or_invalid_scale(self):
        with self.assertRaisesRegex(ValueError, "missing skin"):
            lid_pairs(self.points, self.faces[:3], self.eyes)
        with self.assertRaisesRegex(ValueError, "eye centres"):
            lid_pairs(self.points, self.faces, self.eyes[[0, 0]])

    def test_wet_crossing_only_at_midpoint_and_inverted_volume(self):
        class Pass:
            times = np.array([0., 0.125])
            tet = np.array([[0, 2, 1], [0, 1, 3], [0, 3, 2], [1, 2, 3]])
            faces = np.vstack([tet, tet+4])

            def skin(self, index, fraction):
                points = np.vstack([np.zeros(3), np.eye(3)])
                across = 4*(index+fraction)-2
                q = np.vstack([points, points+[across+0.2, 0.1, 0.15]])
                return q*0.0002+[0, 1.7, 0.08], None

        m = Pass()
        row = wet_samples(m)
        self.assertEqual(row["samples"], 3)
        fault, = row["failures"]
        self.assertEqual(fault["time_s"], 0.0625)
        self.assertGreater(fault["pairs"], 0)
        m.faces = m.faces[:, ::-1]
        self.assertEqual(len(wet_samples(m)["failures"]), 3)
        m.times = m.times[:1]
        with self.assertRaisesRegex(ValueError, "animated tear"):
            wet_samples(m)


if __name__ == "__main__":
    result = unittest.TextTestRunner(verbosity=2).run(unittest.defaultTestLoader.loadTestsFromTestCase(Lids))
    if not result.wasSuccessful():
        raise RuntimeError("lid motion sensitivity check failed")
