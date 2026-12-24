"""Area, density and calibrated silhouette controls for the head turn study."""
from copy import deepcopy
import json
from pathlib import Path
import sys
import unittest

import numpy as np

from check_hairline import Groom, band_areas, transition
from check_hair_outline import edges, outline, project, spans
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
