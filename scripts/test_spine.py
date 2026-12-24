"""Analytic joint faces in millimetres, plus the two swapped levels in the atlas."""
import json
from pathlib import Path
import unittest

import numpy as np

from check_spine import CUT_MM, GAP_MM, apart, column, cut, joint_status, load, measure, wrong


FACES = np.array([[0, 1, 2], [0, 3, 1], [1, 3, 2], [2, 3, 0]])


def tetra(points):
    return np.array(points, dtype=float), FACES


class Joints(unittest.TestCase):
    def gap(self, a, b, expected):
        for low, high in ((a, b), (b, a)):
            value = apart(low, high, FACES[:1], FACES[:1])
            self.assertAlmostEqual(value, expected, places=12)

    def test_closest_points_inside_both_edges(self):
        # The edges above and below the origin are perpendicular.
        a = tetra([[-2, 0, 0], [2, 0, 0], [0, -1, -1], [0, 1, -1]])
        b = tetra([[0, -2, .97], [0, 2, .97], [1, 0, 1.97], [-1, 0, 1.97]])
        self.gap(a, b, .97)

    def test_gap_limits_before_rounding(self):
        a = tetra([[0, 0, 0], [2, 0, 0], [0, 2, 0], [0, 0, -1]])
        for z in (GAP_MM[0] - .0004, GAP_MM[1] + .0004):
            b = tetra([[0, 0, z], [2, 0, z], [0, 2, z], [0, 0, z + 1]])
            self.gap(a, b, z)

    def test_edge_pierces_face_away_from_vertices(self):
        a = tetra([[0, 0, 0], [4, 0, 0], [0, 4, 0], [0, 0, -.1]])
        b = tetra([[1, 1, -1], [1, 1, 1], [5, 5, 1], [5, 4, 1]])
        self.gap(a, b, 0.)

    def test_zero_gap_preserves_vertex_containment(self):
        a = tetra([[0, 0, 0], [5, 0, 0], [0, 5, 0], [0, 0, 5]])
        b = tetra([[1, 1, -1], [1, 1, 1], [2, 1, 1], [1, 2, 1]])
        distance = apart(a, b, FACES[:1], FACES[:1])
        self.assertEqual(distance, 0.)
        gaps = {"pierced": distance, "touch": 0., "low": 1., "high": 3., "short": .9996}
        status = joint_status(gaps, GAP_MM)
        self.assertEqual(status["joints_with_inside_vertex"], ["pierced"])
        self.assertEqual(set(status["joints_outside"]), {"pierced", "touch", "short"})

    def test_nested_face_keeps_the_sign_and_depth(self):
        outer = tetra([[0, 0, 0], [5, 0, 0], [0, 5, 0], [0, 0, 5]])
        z = CUT_MM + .0004
        inner = tetra([[1, 1, .1], [2, 1, .1], [1, 2, .1], [1, 1, z]])
        self.gap(outer, inner, -.1)
        self.assertAlmostEqual(cut(outer, inner), z, places=12)
        self.assertAlmostEqual(cut(inner, outer), z, places=12)

    def test_missing_or_collapsed_joint_cannot_supply_a_distance(self):
        a = tetra([[0, 0, 0], [1, 0, 0], [0, 1, 0], [0, 0, 1]])
        b = (a[0] + 2, FACES)
        for patch in (FACES[:0], np.array([[1, 1, 0]])):
            with self.assertRaises(ValueError):
                apart(a, b, patch, FACES[:1])

    def test_missing_canal_rays_are_null_and_fail(self):
        parts, _ = load(Path(__file__).resolve().parents[1] / "assets/anatomy.fpsolid")
        frames, _ = column()
        for a, b in (("T4", "T9"), ("T9", "T4")):
            p, f = parts[a]
            delta = (0, frames[b].y - frames[a].y, frames[b].z - frames[a].z)
            sizes = measure(b, (p + delta, f), frames[b])
            bad = wrong(b, sizes)
            self.assertIsNone(sizes["canal_width"])
            self.assertIsNone(bad["canal_width"])
            json.dumps([sizes, bad], allow_nan=False)


if __name__ == "__main__":
    unittest.main()
