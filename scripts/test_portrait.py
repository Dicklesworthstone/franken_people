"""Synthetic controls for lip folds, lid pockets and tear lines, run in Blender."""
from pathlib import Path
import sys
import unittest

import numpy as np
from mathutils.bvhtree import BVHTree

sys.path.insert(0, str(Path(__file__).resolve().parent))
from check_portrait import (corner_samples, crown_names, lid_pairs, lid_samples, lining_distance,
                            mouth_pairs, wet_samples)


class Lips(unittest.TestCase):
    def test_lining_sample_can_miss_a_crossing(self):
        lining = BVHTree.FromPolygons([(-.01, -.01, 0.), (.01, -.01, 0.), (0., .01, 0.)],
                                      [(0, 1, 2)], all_triangles=True)
        points = np.array([[0., 0., .003], [0., .002, .001], [.001, 0., .002]])
        row = lining_distance(lining, [19], points)
        self.assertEqual((row["crown_vertex"], row["skin_triangle"]), (1, 19))
        self.assertAlmostEqual(row["distance_m"], .001)
        points[1, 2] *= -1
        self.assertEqual(row, lining_distance(lining, [19], points))
        crossed = BVHTree.FromPolygons(points.tolist(), [(0, 1, 2)], all_triangles=True)
        self.assertEqual(lining.overlap(crossed), [(0, 0)])
        for bad in (points[:0], np.array([[0., np.nan, 0.]])):
            with self.assertRaisesRegex(ValueError, "crown vertices"):
                lining_distance(lining, [19], bad)

    def test_arch_must_include_every_declared_crown_exactly_once(self):
        meshes = [dict(name=f"{arch}_{n}_{side}") for n in range(1, 5)
                  for arch in ("lower", "upper") for side in ("R", "L")]
        self.assertEqual(len(crown_names(meshes, 16)), 16)
        self.assertEqual(len(crown_names(meshes[:12], 12)), 12)
        for bad in [meshes[:12], meshes[:-1], meshes[:-1]+meshes[:1], meshes+meshes[:1]]:
            with self.assertRaisesRegex(ValueError, "crowns"):
                crown_names(bad, 16)
        with self.assertRaisesRegex(ValueError, "crowns"):
            crown_names(meshes, 12)

    def test_fold_hidden_by_outer_lip_survives_reindex_and_scale(self):
        # Triangle 0 is outside the box. Triangle 1 hides the fold. Triangle
        # 2 spans the entire box without a single vertex inside it.
        points = np.array([
            [-1, 20, 4], [1, 20, 4], [0, 19, 4],
            [-5, -75, 30], [5, -75, 30], [0, -65, 30],
            [-50, -75, 20], [50, -75, 20], [0, -30, 20],
            [0, -72, 19], [0, -72, 21], [0, -70, 21],
        ], dtype=float)
        eyes = np.array([[32.1, 0., 0.], [-32.1, 0., 0.]])
        faces = np.arange(12).reshape(-1, 3)
        for scale in (0.00071, 1., 1.16):
            shift = np.array([0.3, 1.65, -0.1])
            count, pairs = mouth_pairs(points*scale+shift, faces, eyes*scale+shift)
            self.assertEqual((count, pairs), (3, [[2, 3]]))
        points[9:, 2] -= 3.
        self.assertEqual(mouth_pairs(points, faces, eyes), (3, []))
        with self.assertRaisesRegex(ValueError, "missing skin"):
            mouth_pairs(points, faces[:1], eyes)
        with self.assertRaisesRegex(ValueError, "eye centres"):
            mouth_pairs(points, faces, eyes[[1, 1]])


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

    def test_lids_cross_between_clean_keys_only(self):
        class Fold:
            times = np.array([1., 1.25, 2.])
            joints = [0, 1, 2]
            nodes = [dict(name=name) for name in ("head", "eye.L", "eye.R")]

            def transforms(self, index, fraction):
                return np.repeat(np.eye(4)[None], 3, axis=0)

            def skin(self, index, fraction):
                points = self.vertices.copy()
                points[3:6, 0] += 10.*(index + fraction - 0.5)
                return points, self.centres

        skin = Fold()
        skin.vertices = self.points
        skin.faces = self.faces
        skin.centres = np.vstack([np.zeros(3), self.eyes])
        rows = lid_samples(skin)
        self.assertEqual([r["time_s"] for r in rows], [1., 1.125, 1.25, 1.625, 2.])
        fault, = (r for r in rows if r["pairs"])
        self.assertEqual((fault["sample"], fault["fraction"]), (0, 0.5))
        self.assertEqual(fault["first_pairs"], [[0, 1]])
        for times in ([1.], [1., 1.], [1., 0.], [0., np.inf], [0., np.nan]):
            skin.times = np.array(times)
            with self.assertRaisesRegex(ValueError, "animated portrait"):
                lid_samples(skin)

    def test_fold_detects_crossing_and_complete_containment_between_keys(self):
        class Solid:
            times = np.array([0., .125])
            faces = np.array([[0, 2, 1], [0, 1, 3], [0, 3, 2], [1, 2, 3]])
            slide = False

            def skin(self, index, fraction):
                points = np.vstack([np.zeros(3), np.eye(3)])
                if self.slide:
                    x = 4*(index+fraction)-2
                    points = points*.15 + [x+self.offset, .2, .2]
                return points*.01 + [.03, 1.7, .08], None

        eye, fold = Solid(), Solid()
        fold.slide = True
        fold.offset = -.05
        row = corner_samples(fold, eye)
        self.assertEqual(row["times_s"], [0., .0625, .125])
        failure, = row["failures"]
        self.assertEqual(failure["time_s"], .0625)
        self.assertGreater(failure["crossings"], 0)
        fold.offset = .1
        failure, = corner_samples(fold, eye)["failures"]
        self.assertLess(failure["radial_gap_mm"], 0)
        self.assertEqual(failure["crossings"], 0)
        fold.offset = 5.
        self.assertFalse(corner_samples(fold, eye)["failures"])
        fold.faces = fold.faces[:, ::-1]
        with self.assertRaisesRegex(ValueError, "inverted"):
            corner_samples(fold, eye)
        fold.times = eye.times*2
        with self.assertRaisesRegex(ValueError, "clocks"):
            corner_samples(fold, eye)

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
    suite = unittest.defaultTestLoader.loadTestsFromModule(sys.modules[__name__])
    result = unittest.TextTestRunner(verbosity=2).run(suite)
    if not result.wasSuccessful():
        raise RuntimeError("portrait motion sensitivity check failed")
