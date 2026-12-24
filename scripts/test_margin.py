"""Positive and damaged controls for the independent margin reader."""
import unittest

import numpy as np

import check_margin as margin
from check_face import Fault


def swept_tube():
    # Reindex the complete mesh so consecutive groups of ten vertices
    # cannot give the right station assignment by coincidence.
    n, m = margin.STATIONS, margin.SIDES
    phi = np.arange(m) * (2*np.pi/m)
    rings = np.array([np.column_stack([np.full(m, 15+i/2), np.sin(phi), np.cos(phi)])
                      for i in range(n)])
    faces = []
    for i in range(n-1):
        for j in range(m):
            a, b = i*m+j, i*m+(j+1) % m
            faces.extend([[a, b, a+m], [b, b+m, a+m]])
    end = (n-1)*m
    for j in range(1, m-1):
        faces.extend([[0, j+1, j], [end, end+j, end+j+1]])
    indices = np.arange(n*m).reshape(n, m).T.ravel()
    return rings.reshape(-1, 3)[indices], np.argsort(indices)[faces]


class MarginTests(unittest.TestCase):
    def test_complete_sweep_reconstructed_from_connectivity(self):
        points, faces = swept_tube()
        rows = margin.rings(points, faces)
        np.testing.assert_allclose(points[rows].mean(axis=1)[:, 0], np.arange(60)/2+15)
        # The other eye has the opposite anatomical sign.
        points[:, 0] *= -1
        np.testing.assert_array_equal(rows, margin.rings(points, faces))

    def test_gap_or_double_wall_breaks_the_wet_line(self):
        points, faces = swept_tube()
        with self.assertRaises(Fault):
            margin.rings(points, faces[1:])
        faces[264] = faces[265]
        with self.assertRaises(Fault):
            margin.rings(points, faces)

    def test_inside_keeps_one_triangle_and_its_edge_weights(self):
        points = np.array([[0., 0., 0.], [1., 0., 0.], [0., 0., 1.]])
        ids = np.array([[0, 1, 2]])
        wet = np.array([[.2, -.05, .3], [.8, .1, .8], [1.03, 0., -.1]])
        pin = margin.attach(wet, points, ids)
        np.testing.assert_allclose(pin.at(points), [[.2, 0., .3], [.5, 0., .5], [1., 0., 0.]])
        points[1, 1] -= 2.
        np.testing.assert_allclose(pin.at(points)[:, 1], [-.4, -1., -2.])

    def test_outer_bank_is_first_skin_from_the_front(self):
        p = np.array([[0., 0., 0.], [2., 0., 0.], [0., 0., 2.]])
        points = np.vstack([p, p-[0., 2., 0.]])
        ids = np.arange(6).reshape(2, 3)
        root = np.array([[.2, 0., .3]])
        pin = margin.attach(root, points, ids, outer=True)
        np.testing.assert_allclose(pin.at(points), [[.2, -2., .3]])
        with self.assertRaises(Fault):
            margin.attach(root+[2., 0., 0.], points, ids, outer=True)

    def test_one_collapsed_or_too_broad_station_fails_at_fitted_scale(self):
        inside = np.zeros((60, 3))
        outside = inside+[0., -2., 0.]

        def errors(scale=1.):
            return list(margin.faults(margin.metrics(inside, outside, inside, inside, scale)))

        self.assertEqual(errors(.75), [])
        self.assertEqual(errors(1.25), [])
        self.assertIn("max_width", errors(1.26)[0])
        outside[37] = inside[37]
        self.assertIn("min_width_mm 0.000000 at station 37", errors()[0])

    def test_slip_and_standoff_are_different_failures(self):
        inner = np.zeros((60, 3))
        outer = inner+[0., -2., 0.]
        initial = inner+[0., .08, 0.]
        wet = initial.copy()
        wet[4, 1] *= -1.
        wet[56, 1] = .11
        errors = list(margin.faults(margin.metrics(inner, outer, wet, initial, 1.)))
        self.assertEqual(len(errors), 2)
        self.assertIn("separation_mm 0.110000 at station 56", errors[0])
        self.assertIn("slip_mm 0.160000 at station 4", errors[1])

    def test_invalid_motion_is_never_a_zero_error(self):
        inner = np.zeros((60, 3))
        outer = inner+[0., -2., 0.]
        outer[10, 2] = np.nan
        with self.assertRaises(Fault):
            margin.metrics(inner, outer, inner, inner, 1.)


if __name__ == "__main__":
    unittest.main()
