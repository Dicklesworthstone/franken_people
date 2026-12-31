"""Known sections and broken controls for check_elbows. Run with python3 -B."""
import unittest

import numpy as np

from check_arms import Fault, coverage, elbow_stops
from check_elbows import ADULTS, compare, confirm_turns, section, sequence, turns, weight_range


def box(x0, x1, size=1., base=0):
    # Open ends at z = 0 and z = 2, cut through the middle.
    ring = [(x0, -size), (x1, -size), (x1, size), (x0, size)]
    p = np.array([(x, y, z) for z in (0., 2.) for x, y in ring])
    f = []
    for i in range(4):
        j = (i + 1) % 4
        f.extend(((i, j, j + 4), (i, j + 4, i + 4)))
    return p, np.array(f) + base


def cut(p, f, x=0., divide=(0., 0., 1.)):
    return section(p, f, np.array([x, 0., 1.]), np.array([0., 0., 1.]), np.array(divide))


class RayCount(unittest.TestCase):
    def test_coverage_must_describe_this_file_and_each_bone(self):
        bones = {"ULNA_R": (range(4), []), "RADIUS_R": (range(6), [])}
        records = [dict(name=name + " · example", tested=len(p), outside=0, ambiguous=0, overlapped=0)
                   for name, (p, _) in bones.items()]
        result = dict(sha256="file", count=2, tested=10, outside=0, ambiguous=0, overlapped=0, records=records)
        coverage(result, bones, "file", 0)
        with self.assertRaisesRegex(Fault, "different file"):
            coverage(result, bones, "other", 0)
        with self.assertRaisesRegex(Fault, "missing bone"):
            coverage(dict(result, records=records[:1]), bones, "file", 0)
        with self.assertRaisesRegex(Fault, "rays per bone"):
            coverage(dict(result, records=[dict(r, tested=5) for r in records]), bones, "file", 0)
        with self.assertRaisesRegex(Fault, "inconsistent tested"):
            coverage(dict(result, tested=0), bones, "file", 0)
        with self.assertRaisesRegex(Fault, "ray checker exit"):
            coverage(result, bones, "file", 1)
        records[0]["outside"] = result["outside"] = 1
        coverage(result, bones, "file", 1)
        with self.assertRaisesRegex(Fault, "ray checker exit"):
            coverage(result, bones, "file", 0)


class Section(unittest.TestCase):
    def test_deep_fold_closes_each_half_at_crease(self):
        p, f = box(-2., 3.)
        self.assertAlmostEqual(cut(p, f), 10.)
        # From the hinge, x+z=0 intersects z=1 at x=-1.
        self.assertAlmostEqual(cut(p, f, divide=(1., 0., 1.)), 8.)
        self.assertAlmostEqual(cut(p, f[:, ::-1], -1.5, (-1., 0., -1.)), 2.)

    def test_another_arm_or_trunk_can_also_cross_the_plane(self):
        p, f = box(-1., 2.)
        q, g = box(4., 6., 3., len(p))
        both, faces = np.vstack((p, q)), np.vstack((f, g))
        self.assertAlmostEqual(cut(both, faces), 6.)
        self.assertAlmostEqual(cut(both, faces, 5.), 12.)
        self.assertIsNone(cut(both, faces, 3.))
        self.assertIsNone(cut(both, faces[1:]))

    def test_ambiguous_section_has_no_area(self):
        p, f = box(-1., 1.)
        q, g = box(-0.5, 0.5, 0.5, len(p))
        self.assertIsNone(cut(np.vstack((p, q)), np.vstack((f, g))))

    def test_turn_comparisons_and_open_rings_fail_independently(self):
        def row(bend, turn, area, hits=0):
            return dict(side="left", turn_deg=turn, bend_deg=bend, area_m2={"one": area},
                        intersections=hits, cone_m3=1.)
        rows = [row(0, 0, 1.), row(0, 80, 1.04), row(45, 80, .98),
                row(90, 80, 1.06), row(120, 0, 1., 1), row(145, 0, None)]
        self.assertEqual(compare(rows), 4)
        self.assertEqual(rows[2]["failures"], ["one same_turn"])
        self.assertEqual(rows[3]["failures"], ["one neutral"])
        self.assertEqual(rows[4]["failures"], ["skin crossing"])
        self.assertEqual(rows[5]["failures"], ["one same_turn", "one neutral"])

    def test_adults_are_swept_in_both_directions_with_both_palms(self):
        self.assertEqual(len(set(ADULTS.values())), 20)
        limits = dict(left=145., right=145.)
        keys = sequence(True, limits)["keys"]
        self.assertEqual(len(keys), 90)
        self.assertEqual([k["time_s"] for k in keys], [i / 8 for i in range(90)])
        self.assertEqual([k["pose"]["angles_deg"]["left.elbow"] for k in sequence(False, limits)["keys"]],
                         [0, 0, 45, 90, 120, 145, 145, 145, 120, 90, 45, 0, 0])
        for side in ("left.", "right."):
            actual = [k["pose"]["angles_deg"] for k in keys]
            self.assertEqual({(a[side+"elbow"], a[side+"pronate"]) for a in actual},
                             {(i, j) for i in range(0, 146, 5) for j in (0, -75, 80)})

    def test_each_forearm_stops_at_its_own_exact_angle(self):
        stops = dict(left=126.4, right=129.1)
        for adults in (False, True):
            keys = sequence(adults, stops)["keys"]
            for side, limit in stops.items():
                poses = [k["pose"]["angles_deg"] for k in keys]
                self.assertEqual(max(p[side+".elbow"] for p in poses), limit)
                self.assertEqual({p[side+".pronate"] for p in poses if p[side+".elbow"] == limit},
                                 {-75, 0, 80})
                if adults:
                    self.assertEqual({p[side+".elbow"] for p in poses},
                                     {*range(0, 126, 5), limit})

    def test_missing_or_impossible_sectors_are_refused(self):
        def entry(side):
            return dict(side=side, max_deg=128.3,
                        uncompressed=dict(upper_deg=32., forearm_deg=27., radius_m=0.145, contact_deg=121.),
                        compression_end=dict(upper_deg=28., forearm_deg=23.65, radius_m=0.155, contact_deg=128.35))
        left, right = entry("left"), entry("right")
        def limits(*entries):
            return elbow_stops(dict(fit=dict(elbow_limits=list(entries))))
        self.assertEqual(limits(left, right), dict(left=128.3, right=128.3))
        for invalid in ([left], [right, left], [left, left], [left, dict(right, max_deg=128.4)],
                        [left, dict(right, max_deg=0.)],
                        [left, dict(right, compression_end=dict(right["compression_end"], upper_deg=40.))]):
            with self.assertRaises(ValueError):
                limits(*invalid)

    def test_turn_uses_both_joints_and_survives_quaternion_sign(self):
        t = np.radians(20)
        v = np.array([0., 0., 1.])
        q = np.array([0., 0., np.sin(t), np.cos(t)])
        identity = np.array([0., 0., 0., 1.])
        first, second = np.array([identity, -q]), np.array([identity, q])
        at = {0: {"left.elbow": 90, "left.pronate": 0},
              1: {"left.elbow": 90, "left.pronate": 80}}
        angle, hinge = turns(first, second, v, "left")
        confirm_turns(angle, hinge, "left", at)
        np.testing.assert_allclose(angle, [0, 80])
        np.testing.assert_allclose(turns(first, -second, v, "right")[0], [0, -80])
        missing = np.array([identity, identity])
        with self.assertRaisesRegex(ValueError, "unequal turns"):
            confirm_turns(*turns(missing, second, v, "left"), "left", at)
        with self.assertRaisesRegex(ValueError, "left turn"):
            confirm_turns(*turns(first, missing, v, "left"), "left", at)
        with self.assertRaisesRegex(ValueError, "off-axis"):
            turns(first, second, np.array([1., 0., 0.]), "left")
        with self.assertRaisesRegex(ValueError, "invalid rotation"):
            turns(first, second * 2, v, "left")

    def test_unbounded_or_constant_weights_fail(self):
        def weights(*values):
            return weight_range({(0, "weights"): np.array(values)[:, None]})
        self.assertEqual(weights(0., .2, 1.), [0., 1.])
        for other in (-.01, 1.01, np.nan, np.inf, -.1):
            with self.assertRaisesRegex(ValueError, "invalid correction"):
                weights(0., 1., other)
        for channels in ({}, {(0, "weights"): np.array([[0., 1.], [0., 1.]])}):
            with self.assertRaisesRegex(ValueError, "missing animated"):
                weight_range(channels)


if __name__ == "__main__":
    unittest.main()
