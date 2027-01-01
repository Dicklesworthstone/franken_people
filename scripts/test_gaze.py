"""Negative controls for the exported-eye measurements. No fitted model needed."""
from pathlib import Path
import unittest
from unittest.mock import patch

import numpy as np

import check_gaze as gaze
import study_gaze as study


class GazeTests(unittest.TestCase):
    def test_each_head_keeps_its_camera_and_each_clip_its_light(self):
        rows = [dict(subject=name, clip=case, renderer_sha256="1"*64, lights=[case], optical=[name])
                for name in study.SUBJECTS for case in study.CLIPS]
        study.compare_captures(rows)
        with self.assertRaisesRegex(ValueError, "incomplete"):
            study.compare_captures([*rows[1:], rows[1]])
        for key, value, message in (("renderer_sha256", "2"*64, "renderer"),
                                    ("lights", ["lamp"], "lights"), ("optical", [0], "camera")):
            with self.subTest(key=key), self.assertRaisesRegex(ValueError, message):
                study.compare_captures([*rows[:-1], {**rows[-1], key: value}])

    def test_focus_on_moving_lid_keeps_camera_axis_and_field_size(self):
        distance = .043*1.18/(2*np.tan(np.radians(3.5)))
        axis = np.array([np.sin(np.radians(5)), 0, np.cos(np.radians(5))])
        shot = dict(position=tuple(axis*distance), focus=(0, 0, 0), roll=0, fov=7, mm=.001, sharp=.4)
        camera = study.check_camera(shot)
        self.assertEqual(study.check_camera(dict(shot, sharp=.397)), camera)
        for changed in (dict(position=(0, 0, distance)), dict(position=tuple(axis*distance*1.2)),
                        dict(fov=8), dict(roll=1), dict(sharp=float("inf")), dict(sharp=0)):
            with self.subTest(changed=changed), self.assertRaises(ValueError):
                study.check_camera(shot | changed)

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

    def test_lid_reports_need_all_exports_and_each_midpoint(self):
        models = {name: Path(name+".glb") for name in ("blink", "limits", "follow")}
        roots, folds = [], []
        for name, count in zip(models, (33, 25, 58), strict=True):
            header = dict(file=name+".glb", sha256=name, keys=count, passed=True)
            times = [i/16 for i in range(2*count-1)]
            roots.append(dict(header, strands=364, samples=len(times), times_s=times, failures=[]))
            folds.append(dict(header, samples=[
                dict(sample=i//2, fraction=(i % 2)/2, time_s=t, triangles=12, pairs=0, first_pairs=[])
                for i, t in enumerate(times)]))
        with patch("study_files.digest", lambda path: path.stem):
            for label, rows in (("roots", roots), ("folds", folds)):
                study.verify_lids(label, rows, models)
                with self.assertRaisesRegex(ValueError, "wrong"):
                    study.verify_lids(label, rows[::-1], models)
                with self.assertRaises(ValueError):
                    study.verify_lids(label, rows[:1], models)
            roots[0]["times_s"][1] = 0.
            with self.assertRaisesRegex(ValueError, "lash check for blink"):
                study.verify_lids("roots", roots, models)
            folds[1]["samples"][1]["pairs"] = 1
            with self.assertRaisesRegex(ValueError, "lid check for limits"):
                study.verify_lids("folds", folds, models)
            folds[1]["samples"].pop(1)
            with self.assertRaisesRegex(ValueError, "lid check for limits"):
                study.verify_lids("folds", folds, models)

    def test_corners_need_both_eyes_and_all_midpoints_on_the_same_file(self):
        models = {name: Path(name+".glb") for name in ("blink", "limits", "follow")}
        rows = [dict(file=name+".glb", sha256=name, keys=n, passed=True, corners={
            side: dict(times_s=[i/16 for i in range(2*n-1)], min_radial_gap_mm=.1, failures=[])
            for side in "LR"}) for name, n in zip(models, (33, 25, 58), strict=True)]
        with patch("study_files.digest", lambda path: path.stem):
            study.verify_lids("corners", rows, models)
            with self.assertRaisesRegex(ValueError, "wrong corners input"):
                study.verify_lids("corners", rows[::-1], models)
            limits = rows[1]["corners"]
            left = limits.pop("L")
            with self.assertRaisesRegex(ValueError, "corner check for limits"):
                study.verify_lids("corners", rows, models)
            for key, value in (("failures", [{}]), ("min_radial_gap_mm", -.1),
                               ("min_radial_gap_mm", np.inf), ("times_s", left["times_s"][::2])):
                limits["L"] = {**left, key: value}
                with self.assertRaisesRegex(ValueError, "corner check for limits"):
                    study.verify_lids("corners", rows, models)

    def test_wet_report_rejects_omitted_samples_and_substituted_meshes(self):
        models = {name: Path(name+".glb") for name in ("blink", "limits", "follow", "sweep")}
        rows = [dict(file=name+".glb", sha256=name, keys=n, lines={
            id_: dict(samples=2*n-1, failures=[], volume_m3=[1e-10, 2e-10])
            for id_ in ("film_L", "film_R", "tear_L", "tear_R")})
            for name, n in zip(models, (33, 25, 58, 126), strict=True)]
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

    def test_glance_does_not_pass_for_a_static_eye_blink_or_split_opening(self):
        def slit(a, b):
            mask = np.zeros((140, 220), dtype=bool)
            mask[10:130, a:b] = True
            return mask

        base = slit(80, 160)

        def failures(mask, close=0):
            values = gaze.follow_profile(mask, base, np.radians(-20.), close, 0.)
            return {k for k, v in values.items() if k in gaze.FOLLOW and v > gaze.FOLLOW[k]}

        self.assertFalse(failures(slit(56, 116)))
        self.assertFalse(failures(slit(78, 108), .5))
        self.assertFalse(failures(slit(0, 0), 1))
        self.assertIn("shut_mm", failures(slit(99, 102), 1))
        self.assertIn("gap_error_mm", failures(slit(56, 116), .5))
        for a, b in [(80, 160), (83, 143), (104, 184)]:
            self.assertIn("lower_error_mm", failures(slit(a, b)))
        cut = slit(56, 116)
        cut[30, 70] = False
        self.assertIn("split_columns", failures(cut))
        cut = slit(56, 116)
        cut[:, 161:166] = True
        self.assertIn("outside_mm2", failures(cut))
        with self.assertRaisesRegex(gaze.face.Fault, "opening"):
            failures(slit(0, 0))

    def test_follow_owns_its_clip_and_its_denominator(self):
        clip = study.read(study.HERE / study.CLIPS["follow"])
        times = np.arange(58) / 8
        for key in clip["keys"]:
            pose = key["pose"]
            for side in ("left", "right"):
                self.assertEqual(pose["expression"][side+".lid_follow"], -pose["angles_deg"]["eyes_up"]/25)
        for side in "LR":
            commands = list(gaze.schedule(clip["keys"], side, times))
            self.assertAlmostEqual(commands[8][1], np.radians(-20))
            self.assertEqual([i for i, r in enumerate(commands) if r[2] == 1.], [15, 24, 33])
        with patch("study_files.digest", lambda path: path.stem):
            for label, field, names in [("follow", "side", "LR"),
                                        ("margins", "mesh", ("tear_L", "film_L", "tear_R", "film_R"))]:
                poses = [{"time_s": t, field: s} for t in times for s in names]
                model = Path("follow.glb")
                row = dict(file=model.name, sha256="follow", clip_sha256="lid-follow", passed=True,
                           samples=58, failures=[], poses=poses)
                study.verify_follow(label, row, model)
                for bad in [dict(sha256="old"), dict(clip_sha256="blink"), dict(poses=poses[:-1]),
                            dict(poses=poses[:-1] + [poses[0]]), dict(samples=1)]:
                    with self.assertRaises(ValueError):
                        study.verify_follow(label, row | bad, model)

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
