"""Control the leg sweep, motion channels and capped volume in check_knees."""
import unittest

import numpy as np

from check_knees import (ADULTS, CUTS, FPS, SIDES, cap, check_weights, inputs, poses,
                         read_angles, reversed_faces, summarize, volume)
from test_elbows import box


class Boundary(unittest.TestCase):
    def test_both_end_caps_follow_their_own_material_rims(self):
        points, faces = box(-1., 1.)
        shell, rims = cap(faces, len(points))
        self.assertEqual(sorted(len(r) for r in rims), [4, 4])
        points = np.vstack([points, *(points[r].mean(axis=0) for r in rims)])
        # Closing to the knee itself would vary with the choice of origin.
        self.assertAlmostEqual(volume(points, shell), 8.)
        self.assertAlmostEqual(volume(points + [2., 7., -4.], shell), 8.)
        self.assertFalse(len(reversed_faces(points, faces)))

    def test_bad_boundaries_cannot_stand_in_for_caps(self):
        points, faces = box(-1., 1.)
        flipped = faces.copy()
        flipped[0] = faces[0, ::-1]
        for broken in (flipped, faces[:-2], np.vstack([faces, faces[:1]])):
            with self.subTest(mesh=broken), self.assertRaises(ValueError):
                cap(broken, len(points))
        with self.assertRaisesRegex(ValueError, "collapsed"):
            reversed_faces(points, np.array([[0, 0, 1]]))


class Tracks(unittest.TestCase):
    def test_demand_covers_the_interval_and_distinguishes_left_from_right(self):
        keys = poses()["keys"]
        self.assertEqual([k["time_s"] for k in keys], [i/8 for i in range(48)])
        pairs = [tuple(k["pose"]["angles_deg"][s+".knee"] for s in SIDES) for k in keys]
        self.assertEqual(len(set(pairs)), len(pairs))
        for a in [*range(0, 131, 5), 116]:
            self.assertIn((a, a), pairs)
        for a in [115.99, 116., 116.01, 129.99, 130.]:
            self.assertIn((60, a), pairs)
            self.assertIn((a, 60), pairs)

    def test_both_quaternion_signs_but_only_one_hinge_direction(self):
        angles = np.array([0., 60., 116., 130.])
        q = np.zeros((4, 4), dtype=np.float32)
        q[:, 0] = np.sin(np.radians(angles/2))
        q[:, 3] = np.cos(np.radians(angles/2))
        q[-1] *= -1.
        np.testing.assert_allclose(read_angles(q, angles), angles, atol=1.e-4)
        mirror = q.copy()
        mirror[:, 0] *= -1
        for wrong in (mirror, q[:, [1, 0, 2, 3]], q[:-1], q[::-1], q * .99):
            with self.subTest(q=wrong), self.assertRaises(ValueError):
                read_angles(wrong, angles)

    def test_each_weight_belongs_to_its_own_side_and_knot(self):
        angles = np.array([0., 60., 116., 130.])
        names = ["Knee.L", "Knee.R", "Flank.L", "Fold.L", "Deep.L"]
        values = np.zeros((4, len(names)))
        values[:, 0] = [0., .5, .8480480962, .9063077870]
        values[2:, 3] = 1.
        values[3, 4] = 1.
        self.assertEqual(check_weights(names, values, "left", angles), [0, 3, 4])
        for wrong in (names[:-1], names[:3]+["Fold.L"]*2, [names[1], names[0], *names[2:]]):
            with self.subTest(names=wrong), self.assertRaises(ValueError):
                check_weights(wrong, values, "left", angles)
        for k in (0, 3, 4):
            broken = values.copy()
            broken[-1, k] = 0
            with self.subTest(k=k), self.assertRaises(ValueError):
                check_weights(names, broken, "left", angles)


class Receipts(unittest.TestCase):
    def test_every_adult_is_required(self):
        rows = [dict(person=name, passed=True) for name in ADULTS]
        report = dict(fits=ADULTS, passed=True, rate_hz=FPS, rows=rows)
        self.assertEqual(len(inputs(report)), 20)
        for partial in (rows[:-1], rows+[rows[0]], rows[1:]+[rows[-1]],
                        [*rows[:-1], dict(rows[-1], passed=False)]):
            with self.assertRaisesRegex(ValueError, "incomplete"):
                inputs(dict(report, rows=partial))

    def test_no_missing_side_control_or_cross_section(self):
        rows = [dict(active=active, frame=i, side=s, volume_ratio=1., hits=int(not active),
                     reversed=0, section_ratios=[1.] * (2*len(CUTS)))
                for active in (True, False) for i in range(48) for s in SIDES]
        for active in (True, False):
            self.assertEqual(summarize(dict(rows=rows), active)["hits"], 0 if active else 96)
            with self.assertRaisesRegex(ValueError, "incomplete"):
                summarize(dict(rows=rows[1:-1]), active)
        rows[14]["section_ratios"][0] = None
        with self.assertRaisesRegex(ValueError, "missing knee section"):
            summarize(dict(rows=rows), True)


if __name__ == "__main__":
    unittest.main()
