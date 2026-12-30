"""Positive and damaged controls for the independent margin reader."""
import unittest

import numpy as np

import check_margin as margin
import study_margin as study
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


def eye_planes(lower=5.6, chart_scale=1.):
    """A flat iris between two lids, each with a 0.1 mm wet rim."""
    def sheet(lo, hi, depth):
        return np.array([[x, depth, z] for x in (-1., 1.) for z in (lo, hi)])

    triangles = np.array([[0, 1, 2], [2, 1, 3]])
    globe = np.vstack([sheet(-10, 10, 0.), [0., 0., 0.], [0., 20., 0.]])
    uv = .5 + globe[:, [0, 2]] / (32. * chart_scale)
    face = np.vstack([sheet(-10, 10, 2.), sheet(-10, -lower, -1.), sheet(3.7, 10, -1.)])
    return {
        "face": (face, np.vstack([triangles + i for i in (0, 4, 8)]), None),
        "globe_L": (globe, triangles, uv),
        "tear_L": (sheet(-lower-.1, -lower+.1, -2.), triangles, None),
        "film_L": (sheet(3.6, 3.8, -2.), triangles, None),
    }


class RestingTests(unittest.TestCase):
    def test_read_the_eyelids_and_the_transparent_rim_separately(self):
        eye = margin.resting_eye(eye_planes(), "L")
        self.assertTrue(eye["passed"])
        self.assertAlmostEqual(eye["lower_mm"], 5.7)
        self.assertAlmostEqual(eye["globe_lower_mm"], 5.6)
        self.assertAlmostEqual(eye["upper_mm"], 3.79)
        self.assertGreater(eye["overlap_chart_mm"], 0.)

    def test_a_small_iris_can_show_white_inside_the_height_band(self):
        eye = margin.resting_eye(eye_planes(chart_scale=.94), "L")
        self.assertAlmostEqual(eye["lower_mm"], 5.7)
        self.assertLess(eye["overlap_chart_mm"], 0.)
        self.assertFalse(eye["passed"])

    def test_a_large_iris_cannot_hide_a_bad_height(self):
        for height in (5., 5.8):
            eye = margin.resting_eye(eye_planes(height, 1.1), "L")
            self.assertGreater(eye["overlap_chart_mm"], 0.)
            self.assertFalse(eye["passed"])

    def test_tilted_gaze_or_missing_pole_is_not_rest(self):
        eye = eye_planes()
        globe, _, uv = eye["globe_L"]
        globe[-1, 0] = 2.
        with self.assertRaisesRegex(Fault, "straight ahead"):
            margin.resting_eye(eye, "L")
        uv[-1, 0] = .6
        with self.assertRaisesRegex(Fault, "poles"):
            margin.resting_eye(eye, "L")

    def test_incomplete_or_divided_column_fails(self):
        for gap in (0, margin.HALF, margin.HALF + 4):
            column = np.zeros(2 * margin.HALF + 1, dtype=bool)
            column[10:-10] = True
            column[gap] = not column[gap]
            with self.assertRaises(Fault):
                margin.interval(column)

    def test_joint_order_and_rigid_parent_in_the_export(self):
        root = dict(children=[0], translation=[2, 3, 4], rotation=[0, 1, 0, 0])
        nodes = [dict(translation=[1, 2, 3]), root]
        child, parent = margin.joint_frames(nodes, [0, 1])
        np.testing.assert_array_equal(parent[:3, 3], [2, 3, 4])
        np.testing.assert_array_equal(child[:3, 3], [1, 5, 1])
        for defect in (dict(scale=[2., 1., 1.]), dict(rotation=[0, 0, 0, 0]), dict(children=[1])):
            with self.assertRaises(Fault):
                margin.joint_frames([defect, root], [0, 1])


def summaries():
    rows = []
    for name, (request, tone) in study.SUBJECTS.items():
        source = dict(id=name, model="model", portrait="head", shapeBasis="basis")
        entries = {"export": dict(id=name)}
        for key in ("margin", "gaze"):
            entries[key] = dict(source=source)
        for lamp in study.LIGHTS:
            entries[lamp] = dict(lights=[lamp, "fill"], renderer="common")
            entries[lamp+"-key"] = dict(lights=[lamp], renderer="common")
            entries[lamp+"-light"] = dict(passed=True)
        checks = {k: dict(exit_status=0, data=v) for k, v in entries.items()}
        rows.append(dict(subject=name, request=request, tone=tone, checks=checks, exit_status=0))
    return rows


class ReceiptTests(unittest.TestCase):
    def test_all_four_distinct_models_and_both_lights_are_required(self):
        valid = summaries()
        study.compare(valid)
        with self.assertRaises(ValueError):
            study.compare(valid[:-1])
        valid[1]["checks"]["margin"]["data"]["source"]["id"] = valid[0]["subject"]
        with self.assertRaises(ValueError):
            study.compare(valid)
        valid = summaries()
        valid[1]["checks"]["portrait-key"]["data"]["lights"] = ["window"]
        with self.assertRaises(ValueError):
            study.compare(valid)

    def test_missing_failed_or_foreign_subchecks_cannot_hide_in_a_green_summary(self):
        for change in ("omit", "fail", "renderer", "basis", "tone", "meter"):
            rows = summaries()
            target = rows[-1]["checks"]
            if change == "omit":
                del target["window-light"]
            elif change == "fail":
                target["gaze"]["exit_status"] = 1
            elif change == "renderer":
                target["window"]["data"]["renderer"] = "different"
            elif change == "basis":
                target["gaze"]["data"]["source"]["shapeBasis"] = "other"
            elif change == "meter":
                target["window-light"]["data"]["passed"] = False
            else:
                rows[-1]["tone"] = rows[0]["tone"]
            with self.subTest(change=change), self.assertRaises(ValueError):
                study.compare(rows)


if __name__ == "__main__":
    unittest.main()
