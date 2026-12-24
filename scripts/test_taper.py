"""Analytic tapered solids and deliberately damaged measurements."""
from copy import deepcopy
import unittest

import numpy as np

from check_taper import series, verify_station


def tube(dx=0.):
    """Rectangular frustum with unequal offsets from a vertical joint span."""
    points = np.array([(dx+scale*x, scale*y, z)
                       for z, scale in [(1., 1.), (0., .5)]
                       for x, y in [(-.03, -.02), (.05, -.02), (.05, .04), (-.03, .04)]])
    faces = []
    for i in range(4):
        j = (i+1) % 4
        faces.extend([[i, i+4, j], [j, i+4, j+4]])
    return points, np.array(faces + [[0, 1, 2], [2, 3, 0], [4, 6, 5], [6, 4, 7]])


def read(points, faces, side=1):
    return list(series(points, faces, np.array([0., 0., 1.]), np.zeros(3), side,
                       {30: "left.forearm_m", 94: "left.wrist_m"}))


class Cuts(unittest.TestCase):
    def test_taper_both_sides_and_second_loop(self):
        points, faces = tube()
        other, more = tube(.11)
        skin = np.vstack([points, other])
        triangles = np.vstack([faces, more+len(points)])
        for sign in (1, -1):
            rows = read(skin * [sign, 1, 1], triangles, sign)
            self.assertEqual(len(rows), 20)
            self.assertEqual([r["fraction"] for r in rows if r["name"]], [.30, .94])
            for row in rows:
                s = 1. - row["fraction"]/2
                for field, value in (("medial", .03), ("lateral", .05), ("anterior", .02),
                                     ("posterior", .04), ("width", .08), ("depth", .06),
                                     ("tape", .28), ("contour", .28)):
                    self.assertAlmostEqual(row[field+"_m"], value*s)
                self.assertAlmostEqual(row["area_m2"], .08*.06*s*s)

    def test_axis_must_be_inside_exactly_one_loop(self):
        with self.assertRaisesRegex(ValueError, "found 0"):
            read(*tube(.1))
        points, faces = tube()
        with self.assertRaisesRegex(ValueError, "found 2"):
            read(np.vstack([points, points*[.5, .5, 1.]]), np.vstack([faces, faces+len(points)]))

    def test_damaged_plane_side_or_tape(self):
        row = next(r for r in read(*tube()) if r["name"])
        item = dict(name=row["name"], side="left", method="convex_hull_of_enclosing_section",
                    reason=None, candidates=1, plane={k:row[k] for k in ("origin_m", "normal")},
                    ring=dict(contains_origin=True, tape_m=row["tape_m"],
                              contour_m=row["contour_m"], area_m2=row["area_m2"]))
        verify_station(row, item, item["ring"]["tape_m"])
        for name in ("side", "origin_m", "normal", "tape_m", "contour_m", "area_m2"):
            with self.subTest(name=name):
                bad = deepcopy(item)
                if name == "side":
                    bad[name] = "right"
                elif name in bad["plane"]:
                    bad["plane"][name][0] += .001
                else:
                    bad["ring"][name] -= .0001
                with self.assertRaises(ValueError):
                    verify_station(row, bad, bad["ring"]["tape_m"])


if __name__ == "__main__":
    unittest.main()
