"""Independent controls for the separation of shoulder motion and inflation."""
import unittest

import numpy as np

from check_breath import diagnose, measure


class Tetrahedron:
    """A tetrahedron of adjustable volume. Its fourth point controls the height."""

    def __init__(self):
        self.doc = {"meshes": [{"extras": {"targetNames": ["Ribs", "Belly"]}}]}
        self.joints = [0, 1]
        self.nodes = [{"name": "upperarm01."+side} for side in ("L", "R")]
        self.times = np.arange(9)/4
        self.strengths = [(0, np.zeros(2))]
        self.motion = (1-np.abs(self.times-1))*0.5
        self.channels = {(0, "weights"): self.motion[:, None]*[0.65, 0.35]}
        self.faces = np.array([[0, 2, 1], [0, 1, 3], [0, 3, 2], [1, 2, 3]])
        self.shoulder_fraction = 0.05
        self.gain = 1.

    def skin(self, i, fraction):
        lift = self.motion[i]
        litres = 1 + lift*self.shoulder_fraction + self.channels[0, "weights"][i].sum()*self.gain
        points = np.array([[0., 0., 0.], [0.1, 0., 0.], [0., 0.1, 0.], [0., 0., 0.6*litres]])
        return points, np.array([[x, lift*0.004, 0.] for x in (0.1, -0.1)])


class Breathing(unittest.TestCase):
    def test_same_motion_and_original_weights(self):
        body = Tetrahedron()
        before = body.channels[0, "weights"].copy()
        rows = measure(body, 0.5)
        self.assertEqual(len(rows), 7)
        self.assertFalse(any(r["failures"] for r in rows))
        self.assertAlmostEqual(rows[3]["shoulder_l"], 0.025)
        self.assertAlmostEqual(rows[3]["gain_l"], 0.5)
        np.testing.assert_array_equal(body.channels[0, "weights"], before)

    def test_opposite_errors_do_not_cancel(self):
        body = Tetrahedron()
        body.shoulder_fraction = 0.16
        body.gain = 0.84
        row = measure(body, 0.5)[3]
        self.assertAlmostEqual(row["full_l"]-row["still_l"], 0.5)
        self.assertEqual(row["failures"], ["trunk inflation", "shoulder volume"])

    def test_missing_lift_and_bad_volume(self):
        self.assertEqual(diagnose(2., 1.5, 1.5, 0.5, [0.001, 0.])["failures"],
                         ["missing shoulder lift"])
        with self.assertRaises(ValueError):
            diagnose(np.nan, 1., 1., 0.5, [0.001, 0.002])

    def test_wrong_clock_or_swapped_channels(self):
        body = Tetrahedron()
        body.times[3] += 0.001
        with self.assertRaisesRegex(ValueError, "clock"):
            measure(body, 0.5)
        body = Tetrahedron()
        body.channels[0, "weights"] = body.channels[0, "weights"][:, ::-1]
        with self.assertRaisesRegex(ValueError, "mis-scaled"):
            measure(body, 0.5)


if __name__ == "__main__":
    unittest.main()
