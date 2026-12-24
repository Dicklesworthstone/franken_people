"""Analytic tapered solids and deliberately damaged measurements."""
from copy import deepcopy
from types import SimpleNamespace
import unittest

import numpy as np

from check_taper import series, verify_station
from study_taper import change, compare_mesh, motion_results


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


class Pairs(unittest.TestCase):
    def test_motion_reader_keeps_order_and_rejects_a_truncated_report(self):
        data = b'Blender\n{"frames":1}\n{"frames":17}\nBlender quit\n'
        self.assertEqual(motion_results(data), [{"frames": 1}, {"frames": 17}])
        with self.assertRaisesRegex(ValueError, "invalid motion report"):
            motion_results(data + b'{"frames":')

    def test_control_rejects_independent_changes_to_skin_and_rig(self):
        base = SimpleNamespace(nodes=[dict(name="root")], joints=[0], parents=[None],
                               vertices=np.eye(3), faces=np.array([[0, 1, 2]]),
                               binds=np.eye(4)[None], weights=np.ones((3, 1)),
                               indices=np.zeros((3, 1), dtype=int))
        self.assertTrue(all(compare_mesh(base, base, True)["identical"].values()))
        for attr in ("vertices", "faces", "binds", "weights", "indices"):
            with self.subTest(attr=attr):
                altered = deepcopy(base)
                getattr(altered, attr).flat[0] += 1
                with self.assertRaises(ValueError):
                    compare_mesh(base, altered, True)

    def test_difference_requires_identical_request_and_stations(self):
        rows = list(read(*tube()))
        base = dict(id="one", basis_sha256="same", posture="fitted_bind",
                    midline=dict(median_m=.003), limbs={"left.forearm": rows})
        current = deepcopy(base)
        current["midline"]["median_m"] = .002
        current["limbs"]["left.forearm"][2]["depth_m"] += .001
        delta = change(base, current)
        self.assertAlmostEqual(delta["median_recess_m"], -.001)
        self.assertAlmostEqual(delta["limbs"]["left.forearm"][2]["depth_m"], .001)
        for field in ("id", "posture", "basis_sha256"):
            with self.assertRaises(ValueError):
                change(base, dict(current, **{field: "other"}))
        for wrong in [rows[:-1], rows[::-1]]:
            with self.assertRaises(ValueError):
                change(base, dict(current, limbs={"left.forearm": wrong}))


if __name__ == "__main__":
    unittest.main()
