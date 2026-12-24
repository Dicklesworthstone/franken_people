"""Negative controls for the exported-eye measurements. No fitted model needed."""
from pathlib import Path
import unittest
from unittest.mock import patch

import numpy as np

import check_gaze as gaze
import study_gaze as study


class GazeTests(unittest.TestCase):
    def test_sweep_contains_both_tight_lids_and_all_twenty_intervals(self):
        clip = study.wet_clip()
        self.assertEqual(clip["easing"], "linear")
        keys = clip["keys"]
        self.assertEqual([k["time_s"] for k in keys], [i/8 for i in range(126)])
        for i, key in enumerate(keys):
            for side in ("left", "right"):
                expression = key["pose"]["expression"]
                self.assertEqual(expression[side+".lid_close"], (i % 21)/20)
                if i == 27:
                    self.assertEqual(expression[side+".lid_tighten"], 1)

    def test_wet_report_rejects_omitted_samples_and_substituted_meshes(self):
        models = {name: Path(name+".glb") for name in ("blink", "limits", "sweep")}
        rows = [dict(file=name+".glb", sha256=name, keys=n, lines={
            id_: dict(samples=2*n-1, failures=[], volume_m3=[1e-10, 2e-10])
            for id_ in ("film_L", "film_R", "tear_L", "tear_R")})
            for name, n in zip(models, (33, 25, 126), strict=True)]
        with patch("study_files.digest", lambda path: path.stem):
            study.verify_wet(rows, models)
            with self.assertRaises(ValueError):
                study.verify_wet(rows[:2], models)
            with self.assertRaisesRegex(ValueError, "wrong wet check"):
                study.verify_wet(rows[::-1], models)
            rows[-1]["lines"]["tear_R"]["samples"] = 126
            with self.assertRaisesRegex(ValueError, "sweep tear_R"):
                study.verify_wet(rows, models)

    def test_about_joint_not_mean_of_points(self):
        joint = np.array([32., -67., 1688.])
        # More points on the anterior hemisphere. Their mean is not the joint.
        points = joint + np.array([[0., -16., 0.], [10., -10., 2.], [-9., 7., 4.],
                                   [2., -6., 13.], [-1., 3., -13.]])
        yaw = gaze.intended(np.pi / 2, 0.)
        turned = joint + np.column_stack([-(points-joint)[:, 1], (points-joint)[:, 0],
                                          (points-joint)[:, 2]])
        self.assertGreater(np.linalg.norm(turned.mean(0) - points.mean(0)), 1.)
        self.assertEqual(list(gaze.faults(gaze.rotation(points, turned, joint, yaw))), [])
        for defect, name in [(points, "turn_deg"), (turned + [0., .5, 0.], "pivot_mm"),
                             (turned * [1., 1., .99], "rigid_mm")]:
            errors = list(gaze.faults(gaze.rotation(points, defect, joint, yaw)))
            self.assertTrue(any(name in text for text in errors), (name, errors))
        with self.assertRaises(gaze.face.Fault):
            gaze.rotation(points, turned * [-1., 1., 1.], joint, yaw)

    def test_exposure_corner_and_closure_are_independent(self):
        opened = np.zeros((60, 80), bool)
        opened[10:50, 25:50] = True
        pink = np.zeros_like(opened)
        pink[4:10, 30:40] = True
        shut = np.zeros_like(opened)

        def failures(globe, fold=pink, close=0.):
            values = gaze.areas(globe, fold, opened, pink, close, 0.)
            return {fault.split()[0] for fault in gaze.faults(values)}

        self.assertEqual(failures(opened), set())
        self.assertEqual(failures(opened, shut), {"corner_change_mm2"})
        self.assertEqual(failures(shut), {"lost_mm2"})
        self.assertEqual(failures(shut, shut, 1.), set())
        extra = opened.copy()
        extra[:, 5:10] = True
        self.assertEqual(failures(extra), {"outside_mm2"})
        slit = shut.copy()
        slit[12, 30:32] = True
        self.assertEqual(failures(slit, shut, 1.), {"shut_mm"})

    def test_exact_clip_clocks_and_commands(self):
        def keys(clip):
            return study.read(Path(__file__).with_name(clip))["keys"]

        blink = keys("lid-motion.json")
        with self.assertRaisesRegex(gaze.face.Fault, "clock"):
            gaze.schedule(blink, "L", np.arange(32) / 8)
        for side, sign in [("L", 1.), ("R", -1.)]:
            gaze_rows = list(gaze.schedule(keys("gaze-limits.json"), side, np.arange(25) / 8))
            self.assertAlmostEqual(gaze_rows[10][0], np.radians(-sign * 25))
            self.assertAlmostEqual(gaze_rows[4][1], np.radians(25))
            rows = list(gaze.schedule(blink, side, np.arange(33) / 8))
            self.assertEqual(rows[14][2], float(side == "L"))
            self.assertEqual(rows[9][2], 1.)
            self.assertEqual(rows[29][2], 1.)

    def test_mismatched_channel_clock(self):
        # Same number of keys. A shifted intermediate time on a single track
        # must be caught even if the last track carries the right clock.
        class File:
            doc = {"asset": {}, "nodes": [{}], "skins": [{"joints": [0], "inverseBindMatrices": 0}],
                   "animations": [{"samplers": [{"input": i, "output": 3} for i in (1, 2)],
                                   "channels": [{"sampler": i, "target": {"node": 0, "path": kind}}
                                                for i, kind in enumerate(("translation", "rotation"))]}]}

            def table(self, index):
                return [np.eye(4), np.array([[0.], [.15], [.25]]),
                        np.array([[0.], [.125], [.25]]), np.zeros((3, 3))][index]

        with patch.object(gaze.face, "File", return_value=File()):
            with self.assertRaisesRegex(gaze.face.Fault, "different frame times"):
                gaze.face.Head(None)


if __name__ == "__main__":
    unittest.main()
