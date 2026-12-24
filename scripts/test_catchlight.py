"""Controls for reflected angles and the relative brightness of white under a lid."""
import unittest
from pathlib import Path
from tempfile import TemporaryDirectory

import numpy as np

import check_catchlight as optical
from check_face import Fault
from study_command import digest


def span(left, right):
    t = np.linspace(-1.3, 1.3, 157)
    # A rectangular reflection with a small soft edge.
    light = np.clip(.5 + 8*np.minimum(t-left, right-t), 0., 1.)
    return optical.extent(t, light, np.zeros(3), np.array([.3, .2, 2.]), np.array([.4, 0., 0.]))


class ReflectionTests(unittest.TestCase):
    def test_angular_span_includes_off_axis_projection(self):
        d = span(-1., 1.)
        self.assertAlmostEqual(d["expected_rad"], d["measured_rad"])
        self.assertNotAlmostEqual(d["expected_rad"], 2*np.arctan(.4/2.))
        self.assertFalse(list(optical.faults({}, {"horizontal": d})))

    def test_clipped_key_and_wrong_lamp_both_fail(self):
        # A real straight-on eye obscured the top of the key at about +0.38
        # half-heights while its bottom still reached the expected edge.
        self.assertTrue(list(optical.faults({}, {"vertical": span(-1., .38)})))
        self.assertTrue(list(optical.faults({}, {"horizontal": span(-.7, .7)})))
        with self.assertRaises(Fault):
            span(-.8, 1.4)
        with self.assertRaises(Fault):
            span(.1, .7)

    def test_screen_samples_interpolate_the_unclipped_values(self):
        pixels = np.array([[0., 1.], [2., 3.]])
        self.assertAlmostEqual(optical.bilinear(pixels, np.array([[.5, .75]]))[0], 2.)
        with self.assertRaises(Fault):
            optical.bilinear(pixels, np.array([[-.2, .2]]))

    def test_real_cap_branch_wins_and_a_gap_is_rejected(self):
        positions = np.array([[-2., -1., 0.], [2., -1., 0.], [0., 4., 0.]])
        tri = np.arange(6).reshape(2, 3)
        p = np.vstack([positions+[0., 0., 2.], positions])
        uv = p[:, :2]
        steps, rows = optical.section(p, uv, tri, p[:, 2], 0)
        np.testing.assert_allclose(rows[:, 0], steps, atol=1e-12)
        np.testing.assert_allclose(rows[:, 2], 0.)
        with self.assertRaises(Fault):
            optical.section(p, uv*.3, tri, p[:, 2], 0)

    def test_shadow_must_be_present_on_both_sides(self):
        visible = np.ones((80, 240), bool)
        image = np.ones_like(visible, dtype=float)
        image[:10] = .65
        result = optical.shade_bands(visible, image, 120., 10.)
        self.assertFalse(list(optical.faults(result, {})))
        image[:10, 120:] = 1.
        result = optical.shade_bands(visible, image, 120., 10.)
        errors = list(optical.faults(result, {}))
        self.assertEqual(len(errors), 1)
        self.assertIn("temporal", errors[0])
        visible[:, 30] = False
        with self.assertRaises(Fault):
            optical.shade_bands(visible, image, 120., 10.)

    def test_luminance_reader_rejects_a_different_buffer(self):
        with TemporaryDirectory() as root:
            path = Path(root)/"000-iris.rgba32f"
            path.write_bytes(np.ones(8, dtype="<f4").tobytes())
            shot = dict(file="000-iris.png", result={}, linear=dict(
                file=path.name, format="rgba32float-le", sha256=digest(path)))
            size = dict(height=1, width=2)
            _, light = optical.meter(path.parent, shot, size)
            np.testing.assert_allclose(light, 1.)
            shot["linear"]["sha256"] = "0"*64
            with self.assertRaises(Fault):
                optical.meter(path.parent, shot, size)


if __name__ == "__main__":
    unittest.main()
