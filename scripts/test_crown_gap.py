"""Small, analytic controls for the unsigned crown-to-skin distance."""
from pathlib import Path
import unittest

import numpy as np

from check_crown_gap import candidates, closest, inspect, measure


class Features(unittest.TestCase):
    def test_truncated_file_cannot_supply_a_measurement(self):
        buf = b"glTF\x02\0\0\0" + (32).to_bytes(4, "little") + bytes(16)
        with self.assertRaisesRegex(ValueError, "file length"):
            inspect(Path("truncated.glb"), buf, 16, False)

    def test_two_edge_interiors_beat_every_vertex(self):
        crown = np.array([[[-2., 0, 0], [2, 0, 0], [0, -1, -1]]]) * .001
        face = np.array([[0., -2, 1], [0, 2, 1], [1, 0, 2]]) * .001
        # Prepend an unrelated patch. The witness must retain the original
        # triangle number after the spatial search discards that patch.
        row = measure(crown, np.vstack((face + .1, face)), np.arange(6).reshape(2, 3))
        self.assertEqual(row["skin_triangle"], 1)
        self.assertEqual(row["feature"], "edge to edge")
        self.assertLess(row["distance_m"], row["vertex_bound_m"])
        self.assertAlmostEqual(row["distance_m"], .001)
        np.testing.assert_allclose(row["crown_m"], [0, 0, 0], atol=1e-15)
        np.testing.assert_allclose(row["skin_m"], [0, 0, .001], atol=1e-15)

    def test_crossing_parallel_coplanar_and_face_interior(self):
        plane = np.array([[0., 0, 0], [2, 0, 0], [0, 2, 0]])
        controls = np.array([
            [[.2, .2, -1], [.2, .2, 1], [0, 3, 1]],
            [[3, 0, 0], [5, 0, 0], [3, 1, 0]],
            [[.2, .2, 0], [.3, .3, 0], [.5, .2, 0]],
            [[.3, .3, 1], [.6, .1, 1.5], [.5, .2, 1.5]],
        ])
        fixed = np.repeat(plane[None], len(controls), axis=0)
        for x, y in [(fixed, controls), (controls[:, ::-1], fixed[:, ::-1])]:
            d, p, q, _ = closest(x, y)
            np.testing.assert_allclose(d, [0, 1, 0, 1], atol=1e-15)
            np.testing.assert_allclose(np.linalg.norm(p-q, axis=1), d, atol=1e-15)

    def test_expand_the_initial_search_box(self):
        # A triangle spans the box in projection but the nearer patch is
        # wholly beyond the first search band, in a different plane.
        crown = np.array([[[0., 0, 0], [1, 0, 0], [0, 1, 0]]]) * .001
        far = np.array([[.02, -.005, 0], [-.005, .02, 0], [.02, .02, 0]])
        near = crown[0] + [0, 0, .004]
        row = measure(crown, np.vstack((far, near)), np.arange(6).reshape(2, 3))
        self.assertAlmostEqual(row["distance_m"], .004)
        self.assertEqual(row["skin_triangle"], 1)

    def test_search_drops_no_pair_within_the_bound(self):
        rng = np.random.default_rng(2301)
        a = rng.normal(size=(21, 3, 3)) * np.geomspace(.0001, .01, 21)[:, None, None]
        b = rng.normal(size=(25, 3, 3)) * .002
        rows, cols = np.indices((len(a), len(b))).reshape(2, -1)
        distances, *_ = closest(a[rows], b[cols])
        for bound in (0., .00025, .001, .002):
            visited = np.zeros((len(a), len(b)), bool)
            for i, j in candidates(a, b, bound):
                visited[i, j] = True
            wanted = (distances <= bound).reshape(visited.shape)
            self.assertTrue(wanted.any())
            self.assertTrue(visited[wanted].all())

    def test_damaged_triangles_cannot_supply_a_distance(self):
        intact = np.array([[[0., 0, 0], [1, 0, 0], [0, 1, 0]]])
        collapsed = intact.copy()
        collapsed[0, 1] = collapsed[0, 0]
        for a, b in [(collapsed, intact), (intact, collapsed)]:
            with self.assertRaisesRegex(ValueError, "degenerate"):
                closest(a, b)
        with self.assertRaisesRegex(ValueError, "non-finite"):
            measure(intact, intact[0] * np.nan, np.arange(3)[None])
        with self.assertRaisesRegex(ValueError, "missing skin"):
            measure(intact, intact[0], np.empty((0, 3), int))


if __name__ == "__main__":
    unittest.main()
