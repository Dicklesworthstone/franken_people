"""Unit checks for ratio reporting and independent trunk section selection."""
import math
import unittest

from study_trunk import REFERENCE_M, cross_section, ratios


def walls(x):
    # Closed rings on either side of the cut. No caps are needed for the
    # horizontal plane. An arm beside the trunk must stay out of the tape.
    corners = [(-.2, -.1), (.2, -.1), (.2, .1), (-.2, .1)]
    points = [(x+u, v, z) for z in (.9, 1.1) for u, v in corners]
    faces = []
    for i in range(4):
        j = (i+1) % 4
        faces.extend([(i, j, j+4), (i, j+4, i+4)])
    return points, faces


class Trunk(unittest.TestCase):
    def test_other_loops(self):
        plane = dict(origin_m=[0., 0., 1.], normal=[0., 0., 1.])
        points, faces = walls(0.)
        arm, extra = walls(.5)
        combined = faces + [tuple(i+8 for i in f) for f in extra]
        _, ring = cross_section(points+arm, combined, plane)
        self.assertAlmostEqual(ring["tape_m"], 1.2)
        self.assertAlmostEqual(ring["width_m"], .4)
        self.assertAlmostEqual(ring["depth_m"], .2)
        for wrong in (arm, points+walls(.02)[0]):
            with self.assertRaisesRegex(ValueError, "enclosing"):
                cross_section(wrong, faces if wrong == arm else combined, plane)

    def test_inch_to_metre_and_scaling(self):
        for name, expected in (("chest_m", .93782), ("waist_m", .77804), ("hips_m", .99780)):
            self.assertAlmostEqual(REFERENCE_M[name], expected, places=5)

    def test_signed_misfit(self):
        result = ratios(1.125736, 1., 1.228590 - .131270, 60)
        self.assertEqual(result["n"], 326)
        self.assertEqual(result["chest_over_waist"]["z"], 0.)
        self.assertTrue(result["chest_over_waist"]["within_one_sd"])
        self.assertAlmostEqual(result["hips_over_waist"]["z"], -2.)
        self.assertFalse(result["hips_over_waist"]["within_one_sd"])

    def test_sparse_groups_are_unknown(self):
        for mass, n in ((45, 8), (100, 9)):
            result = ratios(.92, .8, 1., mass)
            self.assertEqual(result["n"], n)
            self.assertAlmostEqual(result["hips_over_waist"]["ratio"], 1.25)
            for name in ("chest_over_waist", "hips_over_waist"):
                self.assertIsNone(result[name]["z"])
                self.assertIsNone(result[name]["within_one_sd"])

    def test_missing_measurement(self):
        for invalid in (math.nan, 0., math.inf, -.3):
            with self.assertRaisesRegex(ValueError, "invalid tape"):
                ratios(1., invalid, 1., 80)


if __name__ == "__main__":
    unittest.main()
