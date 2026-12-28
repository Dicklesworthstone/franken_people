"""Check the two curved Sculta end rings at portrait pack precision."""
from collections import Counter
from pathlib import Path
import sys
import unittest
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "tools"))
from build_portrait import corner_cap, corner_wall
from sculpt import ocular


def area(points, rim):
    """Signed double area after rounding to micrometres."""
    xy = [(round(points[i][0] * 1000), round(points[i][1] * 1000)) for i in rim]
    return sum(x * v - u * y for (x, y), (u, v) in zip(xy, xy[1:] + xy[:1]))


class CornerCaps(unittest.TestCase):
    def test_both_caps_keep_the_boundary_and_winding_after_packing(self):
        # Intercept the native loft input. Blender separately checks its
        # compiled, fitted and posed result in check_portrait.py.
        for side in (1, -1):
            with patch.object(ocular, "loft", lambda rings: rings):
                rings = ocular.caruncle(side)
            for end in (0, -1):
                z, row = rings[end]
                pts = [(x, y, z) for x, y in row]
                rim = tuple(range(len(pts)))
                if end == 0:
                    rim = rim[::-1]
                    fan = [(rim[0], a, b) for a, b in zip(rim[1:], rim[2:])]
                    self.assertTrue(any(area(pts, t) * area(pts, rim) < 0 for t in fan))
                for order in (rim, rim[7:] + rim[:7], rim[::-1]):
                    triangles = corner_cap(pts, order)
                    self.assertEqual(len(triangles), len(rim) - 2)
                    total = area(pts, order)
                    self.assertEqual(sum(area(pts, t) for t in triangles), total)
                    self.assertTrue(all(area(pts, t) * total > 0 for t in triangles))
                    edges = Counter(e for t in triangles for e in zip(t, t[1:] + t[:1]))
                    self.assertTrue(all(n == 1 for n in edges.values()))
                    boundary = {(a, b) for a, b in edges if (b, a) not in edges}
                    self.assertEqual(boundary, set(zip(order, order[1:] + order[:1])))

    def test_opposite_walls_include_the_same_projected_triangles(self):
        for side in (1, -1):
            with patch.object(ocular, "loft", lambda rings: rings):
                rings = ocular.caruncle(side)
            projected = Counter()
            for (z, row), (w, other) in zip(rings, rings[1:]):
                for i in range(len(row)):
                    j = (i+1) % len(row)
                    pts = [(*row[i], z), (*row[j], z), (*other[j], w), (*other[i], w)]
                    quad = (0, 1, 2, 3)
                    def triangles(indices):
                        return {tuple(sorted((round(pts[k][0]*1000), round(pts[k][2]*1000))
                                             for k in tri)) for tri in corner_wall(pts, indices)}
                    expected = triangles(quad)
                    self.assertEqual(len(expected), 2)
                    self.assertEqual(expected, triangles(quad[::-1]))
                    self.assertEqual(expected, triangles((1, 2, 3, 0)))
                    projected.update(expected)
            self.assertEqual(set(projected.values()), {2})

    def test_wall_tie_is_independent_of_winding(self):
        points = [(0, 2, 0), (1, 6, 0), (1, 5, 1), (0, 3, 1)]
        for order in ((0, 1, 2, 3), (1, 0, 3, 2), (3, 0, 1, 2)):
            a, b = corner_wall(points, order)
            self.assertEqual(set(a) & set(b), {0, 2})
        for bad in ((0, 1, 2), (0, 1, 2, 1), (0, 2, 1, 3)):
            with self.assertRaisesRegex(ValueError, "caruncle"):
                corner_wall(points, bad)

    def test_reject_broken_or_crossed_stations(self):
        rim = tuple(range(6))
        points = [(0, 0, 0), (1, 0, 0), (2, 1, 0), (3, 1, 0), (2, 2, 0), (1, 1, 0)]
        for changed in ((1.1, 1, 0), (1, 1, .01), (1, -1, 0), (1, .0001, 0)):
            with self.subTest(changed=changed), self.assertRaisesRegex(ValueError, "caruncle"):
                corner_cap([*points[:-1], changed], rim)
        for bad in (rim[:-1], rim[:-1] + (0,)):
            with self.assertRaisesRegex(ValueError, "caruncle"):
                corner_cap(points, bad)


if __name__ == "__main__":
    unittest.main()
