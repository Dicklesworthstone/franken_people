"""Area, density and calibrated silhouette controls for the head turn study."""
from copy import deepcopy
import json
from pathlib import Path
import sys
import unittest

import numpy as np

from check_hairline import Groom, band_areas, instant, transition
from check_hair_outline import _boundary, edges, outline, project, spans
from study_files import read
from study_hair import publication


class NapeTests(unittest.TestCase):
    def test_bands_clip_both_sides_and_ignore_the_front(self):
        quad = np.array([[-40, -2, -20], [40, -2, -20], [40, 2, -20], [-40, 2, -20]], float)
        points = np.vstack((quad, quad + [0, 0, 40]))
        faces = np.array([[0, 1, 2], [0, 2, 3], [4, 5, 6], [4, 6, 7]])
        grid = np.arange(-3, 4)
        for f in (faces, faces[:, ::-1]):
            np.testing.assert_allclose(band_areas(points, f, grid), [0, 60, 60, 60, 60, 0])
        with self.assertRaisesRegex(ValueError, "no skin"):
            band_areas(points, faces[-2:], grid)

    def test_sloping_triangle_crosses_the_rear_plane(self):
        # The part behind Z=-15 is a similar triangle, half the height.
        points = np.array([[0, 0, -16], [3, 2, -14], [0, 2, -14]], float)
        area = band_areas(points, np.array([[0, 1, 2]]), np.array([0., .5, 1., 2.]))
        np.testing.assert_allclose(area, 3*np.sqrt(2)*np.array([1/16, 3/16, 0.]))

    def test_full_transition_and_a_sharp_edge(self):
        grid = np.arange(-42., 41., 2.)
        y = (grid[:-1] + grid[1:])/2
        area = 140 + y
        for span in (6., 22.):
            t = np.clip((y+18)/span, 0, 1)
            values = area * (1.5*t**2 - t**3)
            result = transition(values, area, grid)
            self.assertAlmostEqual(result["span_mm"], span)
            self.assertAlmostEqual(result["start_mm"], -18.)
            self.assertEqual(result["under_15_mm"], span == 6.)
        with self.assertRaisesRegex(ValueError, "no roots"):
            transition(np.zeros(len(y)), area, grid)

    def test_report_extra_fine_roots_even_when_the_main_cut_tapers(self):
        grid = np.arange(-42., 41., 2.)
        counts = np.r_[np.zeros(10), np.arange(11)*10, np.full(20, 100)]
        area = np.full_like(counts, 200.)
        base = transition(counts, area, grid)
        counts[12:15] += 300
        edge = transition(counts, area, grid)
        self.assertGreater(base["span_mm"], 15)
        self.assertGreater(edge["peak_per_mm2"], 3*base["peak_per_mm2"])
        self.assertEqual(base["upper_mean_per_mm2"], edge["upper_mean_per_mm2"])
        if not edge["converged"]:
            self.assertIsNone(edge["span_mm"])
            self.assertIsNone(edge["under_15_mm"])


class OutlineTests(unittest.TestCase):
    def test_interior_triangle_can_still_win_on_its_last_scan(self):
        # The wide triangle is hidden on all scans. Shorten the last
        # covering strip and the wide triangle must win on scan 2.
        small = np.array([[0., 0., 1.], [1., 0., 1.], [1., 1., 1.]])
        rows = [small + [x, y, 0] for x in range(3) for y in (0, 8)]
        points = np.vstack([*rows, small*[3, 1, 1] + [0, 4, 0]])
        triangles = np.arange(21).reshape(7, 3)
        np.testing.assert_array_equal(_boundary(points, triangles, 0, 3), np.arange(6))
        points[16:18, 0] = 2.5
        line, _, owners = edges(points, triangles, 0, 3, np.arange(7))
        np.testing.assert_array_equal(owners, [[0, 2, 4], [1, 3, 6]])
        self.assertAlmostEqual(-line[1, 2], 4+2.5/3)

    def test_intersection_matches_every_edge_including_ties_and_unseen_scans(self):
        # A separate scalar sweep, with neither rejection nor chunking.
        rng = np.random.default_rng(419)
        for size in (1, 2, 3, 7, 8, 9, 31, 32, 33):
            points = rng.integers(-4, size+5, (180, 3)).astype(float) + .5
            points[:, 2] = np.abs(points[:, 2])
            points[-3:] = points[:3]
            triangles = np.arange(len(points)).reshape(-1, 3)
            ids = np.arange(len(triangles))[::-1]
            for axis in (0, 1):
                nearest = [[(np.inf, 0., -1)]*size for _ in range(2)]
                for tri, owner in zip(triangles, ids, strict=True):
                    for i, j in zip(tri, np.roll(tri, 1), strict=True):
                        a, b = sorted((points[i], points[j]), key=lambda p: p[axis])
                        for k in range(size):
                            if not a[axis] <= k+.5 < b[axis]:
                                continue
                            u = (k+.5-a[axis]) / (b[axis]-a[axis])
                            p = a + u*(b-a)
                            for side, sign in enumerate((1, -1)):
                                winner = (sign*p[1-axis], -p[2], owner)
                                nearest[side][k] = min(nearest[side][k], winner)
                result = edges(points, triangles, axis, size, ids)
                value, negative, order = np.asarray(nearest).transpose(2, 0, 1)
                for actual, expected in zip(result, (value, -negative, order), strict=True):
                    np.testing.assert_array_equal(actual, expected)

    def test_reject_only_triangles_strictly_between_witnesses(self):
        points = np.array([[0., 0., 1.], [1., 0., 1.], [1., 1., 1.]])
        stack = np.vstack([points + [0, y, 0] for y in (0, 3, 6, 6)])
        triangles = np.arange(len(stack)).reshape(-1, 3)
        ids = np.array([0, 1, 3, 2])
        np.testing.assert_array_equal(_boundary(stack, triangles, 0, 1), [0, 2, 3])
        _, _, owners = edges(stack, triangles, 0, 1, ids)
        np.testing.assert_array_equal(owners, [[0], [2]])
        line, depth, owners = edges(stack + [4, 0, 0], triangles, 0, 2, ids)
        self.assertTrue(np.isposinf(line).all())
        self.assertTrue((depth == 0).all() and (owners == -1).all())

    def test_exposure_uses_the_bracketing_glb_keys(self):
        times = (np.arange(73) / 30).astype(np.float32)
        self.assertEqual(instant(times, 0.), (0, 0.))
        self.assertEqual(instant(times, times[-1]), (72, 0.))
        # Rounded 0.1 is late and rounded 0.7 is early.
        for time, expected in [(.1, 2), (.7, 21)]:
            key, fraction = instant(times, time)
            self.assertEqual(key, expected)
            self.assertTrue(0 < fraction < 1)
            a, b = map(float, times[key:key+2])
            self.assertAlmostEqual(a + fraction*(b-a), time)
        for t in (-.1, 2.5, np.nan):
            with self.assertRaisesRegex(ValueError, "outside"):
                instant(times, t)
        for bad in ([], [0., 0.], [0., np.nan], [0., 1., .5]):
            with self.assertRaisesRegex(ValueError, "clock"):
                instant(bad, 0.)

    def test_shorter_crossing_survives_a_longer_single_strand(self):
        x = np.ones(25)
        visible = np.ones(25, dtype=bool)
        visible[17] = False
        owners = np.zeros(25, dtype=int)
        owners[17] = -1
        owners[18:] = 3
        owners[20:22] = 8
        row = spans(x, x, visible, .002, 1, owners)
        self.assertEqual(row["longest"]["distinct_strips"], 1)
        self.assertAlmostEqual(row["longest"]["span_mm"], 32.)
        other = row["longest_multiple"]
        self.assertAlmostEqual(other["span_mm"], 12.)
        self.assertEqual(other["start_px"], [1., 18.5])
        self.assertEqual(other["strip_ids"], [3, 3, 8, 8, 3, 3, 3])
        self.assertEqual(other["strip_changes"], 2)
        owners[20:22] = 3
        self.assertIsNone(spans(x, x, visible, .002, 0, owners)["longest_multiple"])
        visible[17] = True
        with self.assertRaisesRegex(ValueError, "missing strip"):
            spans(x, x, visible, .002, 0, owners)

    def test_projection_inverse_depth_and_clipped_neck(self):
        camera = dict(focus=[0, 0, 0], position=[0, 0, 1], fov=90, roll=0)
        projected, step = project(np.array([[0, 0, 0], [.5, 1, -1]]), camera, 200, 100)
        np.testing.assert_allclose(projected, [[100, 50, 1], [112.5, 25, .5]])
        self.assertAlmostEqual(step, .02)
        with self.assertRaisesRegex(ValueError, "behind"):
            project(np.array([[0., 0., 2.]]), camera, 200, 100)
        triangle = np.array([[0, -1, 1], [6, -1, 1], [0, 5, .5]], float)
        extent, inverse, _ = edges(triangle, np.array([[0, 1, 2]]), 1, 3)
        np.testing.assert_allclose(extent, [[0, 0, 0], [-4.5, -3.5, -2.5]])
        np.testing.assert_allclose(inverse, [[.875, 19/24, 17/24]]*2)

    def test_strip_at_the_near_edge_survives_triangle_order_and_chunk_boundaries(self):
        tri = np.array([[0., 0., 1.], [0., 5., 1.], [4., 5., 1.]])
        points = np.vstack((tri, tri+[0, 0, 1], tri+[0, 0, 1]))
        indices = np.repeat(np.arange(9).reshape(3, 3), [32768, 1, 1], axis=0)
        ids = np.repeat([0, 2, 1], [32768, 1, 1])
        for step in (1, -1):
            _, inverse, owners = edges(points, indices[::step], 1, 6, ids[::step])
            np.testing.assert_array_equal(owners, [[1]*5 + [-1]]*2)
            np.testing.assert_allclose(inverse, [[2]*5 + [0]]*2)

    def test_straight_chord_stops_at_a_gap_bend_or_jump(self):
        a = np.full(22, 7.)
        inv = np.full_like(a, 2.)
        mask = np.ones(len(a), bool)
        def probe():
            return spans(a, inv, mask, .002, 1)["longest"]
        first = probe()
        self.assertEqual(first["samples"], 22)
        self.assertAlmostEqual(first["span_mm"], 21.)
        self.assertEqual(first["start_px"], [7., .5])
        self.assertEqual(first["end_px"], [7., 21.5])
        mask[10] = False
        self.assertAlmostEqual(probe()["span_mm"], 10.)
        mask[10] = True
        a[11:] = 12.
        self.assertAlmostEqual(probe()["span_mm"], 10.)
        a[:] = 7.
        a[10] += .6
        self.assertLess(probe()["span_mm"], 21.)
        # The nearest point sets the scale, even if it is between both ends.
        a[10] = 7.
        inv[10] = 3.
        self.assertAlmostEqual(probe()["span_mm"], 14.)

    def test_skin_in_front_of_the_outline_and_long_exposed_side(self):
        camera = dict(focus=[0, 0, 0], position=[0, 0, 1], fov=90, roll=0)
        def square(dx):
            p = .001*np.array([[-10, -10, 0], [10, -10, 0], [10, 10, 0], [-10, 10, 0]], float)
            return p+[dx, 0, 0], np.array([[0, 1, 2], [2, 3, 0]])
        with self.assertRaisesRegex(ValueError, "no outer"):
            outline((square(0), square(0), np.zeros(2, int)), camera, 2000, 2000)
        row = outline((square(0), square(.005), np.zeros(2, int)), camera, 2000, 2000)
        self.assertEqual(row["inspect_over_10_mm"], ["right"])
        self.assertEqual(row["multiple_over_10_mm"], [])
        self.assertAlmostEqual(row["sides"]["right"]["longest"]["span_mm"], 19.)
        self.assertEqual(row["sides"]["right"]["longest"]["strip_ids"], [0]*20)
        self.assertIn('"span_mm"', json.dumps(row, allow_nan=False))


def check_receipts(path):
    """Change one field at a time in the receipt for a real 26-year-old bob."""
    groom = Groom(path)
    original = read(path.with_suffix(".log"))
    publication(original, path, groom, 26)
    for detail, field, value, reason in (
        ("artifact", "published", False, "wrong portrait"),
        ("artifact", "sha256", "0"*64, "wrong portrait"),
        ("person", "id", "another person", "different fit"),
        ("appearance", "hair", "crop", "different fit"),
        ("playback", "inherited_evidence", True, "different fit"),
        ("motion", "samples", 72, "incomplete turn"),
    ):
        report = deepcopy(original)
        report["data"][detail][field] = value
        try:
            publication(report, path, groom, 26)
        except ValueError as err:
            if reason not in str(err):
                raise
        else:
            raise AssertionError(f"accepted changed {field}")
        print(json.dumps(dict(file=path.name, sha256=groom.sha, damage=field, rejected=True)), flush=True)


if __name__ == "__main__":
    if len(sys.argv) == 2 and sys.argv[1].endswith(".glb"):
        check_receipts(Path(sys.argv[1]))
    else:
        unittest.main()
