"""Regression controls for GLB split lids, globe dimensions and neutral pupils."""
import unittest

from check_lids import SKIN, adult_size, compare, diameter, join_skin, pupil


class NeutralLids(unittest.TestCase):
    def test_the_two_moving_patches_have_their_own_index_spaces(self):
        parts = {
            name: ([(x, i, z) for x, z in [(0, 0), (1, 0), (0, 1)]], [(0, 1, 2)])
            for i, name in enumerate(SKIN)
        }
        self.assertEqual(join_skin({'face': parts['face']}), parts['face'])
        points, triangles = join_skin(dict(reversed(list(parts.items()))))
        self.assertEqual(triangles, [(0, 1, 2), (3, 4, 5), (6, 7, 8)])
        for i, triangle in enumerate(triangles):
            self.assertEqual([points[k][1] for k in triangle], [i]*3)
        for missing in SKIN:
            with self.assertRaisesRegex(ValueError, "incomplete"):
                join_skin({k:v for k,v in parts.items() if k != missing})

    def test_the_ruler_cannot_shrink_with_the_globe_or_average_out_a_bad_eye(self):
        def width(centre, radius):
            return diameter(([(centre-radius, 0., 0.), (centre+radius, 0., 0.)], []))

        self.assertTrue(adult_size(dict(L=width(32., 12.1), R=width(-32., 12.1))))
        self.assertTrue(adult_size(dict(L=23., R=25.)))
        self.assertFalse(adult_size(dict(L=width(32., 15.), R=width(-32., 15.))))
        for left,right in [(22.9, 25.1), (24., 30.), (30., 24.), (24., 22.99)]:
            self.assertFalse(adult_size(dict(L=left, R=right)))
        self.assertFalse(adult_size(dict(L=24.)))
        for radius in (0., float("nan"), float("inf")):
            with self.assertRaises(ValueError):
                width(32., radius)


class NeutralPole(unittest.TestCase):
    def test_front_is_negative_y_and_cannot_be_chosen_by_vertex_order(self):
        front = (31., -80., 1650.)
        back = (31., -50., 1650.)
        nasal = (29., -81., 1650.)
        for points in [(front, back, nasal), (back, front, nasal)]:
            self.assertEqual(pupil(points, [(.5, .5), (.5, .5), (.45, .5)]), front)
        for points in [(), (front,), (front, front), (front, back, nasal),
                       (front, (31., float("nan"), 0.))]:
            with self.assertRaises(ValueError):
                pupil(points, [(.5, .5)]*len(points))

    def test_each_coordinate_and_side_are_checked(self):
        base = dict(id="one", pupil_mm={"L": [31., -80., 1650.], "R": [-31., -80., 1650.]})
        self.assertTrue(compare(base, base)["passed"])
        with self.assertRaises(ValueError):
            compare(base, dict(base, id="two"))
        for side in "LR":
            for axis in range(3):
                current = {k: p.copy() for k, p in base["pupil_mm"].items()}
                current[side][axis] += 2.72 if axis == 1 else .02
                shift = compare(dict(base, pupil_mm=current), base)
                self.assertFalse(shift["passed"])
                self.assertGreater(shift["shift_mm"][side], shift["limit_mm"])


if __name__ == "__main__":
    unittest.main()
