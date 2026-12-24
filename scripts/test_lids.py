"""Regression controls for neutral GLB pupil positions in body millimetres."""
import unittest

from check_lids import compare, pupil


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
