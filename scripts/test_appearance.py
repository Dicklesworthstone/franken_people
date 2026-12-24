"""Synthetic controls for the paired appearance study. No external photographs here."""
from copy import deepcopy
import math
import unittest

import numpy as np
from PIL import Image

import appearance_capture as cap
import appearance_comparison as comparison
import appearance_metrics as m
import study_appearance as study


def synthetic():
    """A broad ridge, a tilted boundary and a fine, nonperiodic field."""
    y, x = np.mgrid[:m.SIDE, :m.SIDE]
    generator = np.random.Generator(np.random.PCG64(303))
    z = generator.normal(size=x.shape)
    grey = 30 + 24*np.exp(-((y-x/8-70)/9)**2) + 16*(y < x/4 + 80) + z
    return np.stack([grey, z/4 + 4, x/20], axis=-1)


def cameras():
    # Synthetic eye spacing defines the local coordinate unit.
    height = 1.70
    joints = {"eye.L": np.array([.0321, 1.55, 0]), "eye.R": np.array([-.0321, 1.55, 0])}
    lens = cap.camera("body", height, joints)
    spec = cap.shot_spec("body")
    lens.update(sharp=4., fov=spec["fov"], roll=spec["roll"])
    rig = deepcopy(cap.LIGHTS["softbox"])
    features = {k: dict(ran=v, requested=v) for k, v in
                (("shadows", True), ("scattering", False), ("environment", False))}
    photo = dict(count=cap.FRAMES, lensRadiusM=.0035, bounce=0, stage=False,
                 exposure=rig["exposure"], sky=rig["sky"], aim=lens["focus"].copy())
    result = dict(view="body", time=0, height=height, preset="studio", setup="softbox", errors=[],
                  rust=dict(initialized=True, enabled=True), photograph=photo, lights=rig["lamps"],
                  clay=dict(color="a6a6a6", roughness=.78, hidden=0),
                  taken=dict(frames=rig["frames"], spread=False), executed=dict(features=features),
                  optical=lens)
    return dict(shot=spec, result=result), height, joints, ([0, .85, 0], dict(body=4.))


def inventory():
    for s in cap.SUBJECTS:
        for part, regions in cap.PARTS.items():
            for light in cap.LIGHTS:
                yield dict(exit_status=0, part=part, subject=s, light=light, modules={"core": "a"},
                           renderer=part, frames={r: dict(file=r+".png") for r in regions},
                           glb=dict(model="v1"))


class ComparisonTests(unittest.TestCase):
    def test_pose_is_independent_of_the_current_thumb_preset(self):
        still = cap.standing_pose("grey")
        self.assertEqual(still, cap.standing_pose("head"))
        for side in ("left", "right"):
            self.assertEqual(still["angles_deg"][side+".thumb"], 10)
        self.assertEqual(len(still["angles_deg"]), 14)
        raised = cap.standing_pose("limbs")
        self.assertEqual(raised["angles_deg"].pop("left.shoulder"), 44)
        self.assertEqual(raised, still)
        self.assertEqual(len(cap.standing_pose("limbs")["angles_deg"]), 15)
        with self.assertRaises(ValueError):
            cap.standing_pose("other")

    def test_distinct_defects_and_crops(self):
        original = synthetic()
        other = original.copy()
        other[::4, :, 0] += 25
        d = m.controls(original, other)
        self.assertEqual(d["identical"], 0)
        self.assertLess(d["adjacent_crop"], d["different_region"])
        for operation in ("gain", "blur", "tile", "noise"):
            self.assertGreater(d[operation], 0)

    def test_response_direction_and_levels(self):
        x = np.zeros((m.SIDE, m.SIDE, 3))
        x[..., 0] = np.arange(m.SIDE) / 2
        y = np.zeros_like(x)
        f = m.compare(x, y)
        g = m.compare(y, x)
        self.assertEqual(f["sliced_w1"], g["sliced_w1"])
        self.assertEqual([b["step_px"] for b in f["bands"]], list(m.SCALES))
        for item in f["bands"]:
            self.assertEqual(item["direction_deg"], 0)
            self.assertAlmostEqual(item["direction_w1"], item["step_px"]/2)
        with self.assertRaisesRegex(ValueError, "different patch"):
            m.compare(x, x[1:])
        with self.assertRaisesRegex(ValueError, "incomplete"):
            m.distance([], [])

    def test_highlight_has_two_sides(self):
        peak = np.array([0., 0., 1., 2., 3., 2., 1., 0., 0.])
        profile = m.highlights(np.tile(peak, (18, 1)))
        self.assertAlmostEqual(profile["width_px"], 3.)
        self.assertEqual(profile["profiles"], 18)
        self.assertIsNone(m.highlights(np.tile(peak[:5], (8, 1)))["width_px"])

    def test_neutral_lab_and_shadow_direction(self):
        image = np.array([[[0, 0, 0], [255, 255, 255]]], dtype=np.uint8)
        np.testing.assert_allclose(m.srgb(image), [[[0, 0, 0], [100, 0, 0]]], rtol=0, atol=.0001)
        # Reversing the scan must keep dark minus bright, including sign.
        step = np.zeros((12, 12, 3))
        step[:, 6:] = [90, -3, 6]
        for patch in [step, step[:, ::-1], step.transpose(1, 0, 2)]:
            self.assertEqual(m.edge_colour(patch)["dark_minus_light_ab"], [3., -6.])

    def test_body_uses_only_exterior(self):
        patch = np.zeros((m.SIDE, m.SIDE, 3))
        with self.assertRaisesRegex(ValueError, "outline"):
            m.silhouette(patch)
        patch[4:-4, 56:99] = [65, -8, 16]
        original = m.silhouette(patch)
        patch[:, 65:92] = 0
        np.testing.assert_array_equal(m.silhouette(patch), original)
        feature = m.describe(original, "body")
        self.assertEqual(set(feature), {"curvature"})
        self.assertEqual(feature["curvature"]["mean_turn_rad"], 0.)
        self.assertIsNone(m.palettes(None, "body", None))
        with self.assertRaisesRegex(ValueError, "window"):
            m.patch(Image.new("RGB", (32, 32)), (1, 1, 32))

    def test_zero_and_repeated_studies_are_disallowed(self):
        for shots in ([], list(inventory())[1:], list(inventory())*2):
            with self.assertRaises(ValueError):
                study.inventory(shots)
        with self.assertRaises(ValueError):
            comparison.index({"views": []})
        with self.assertRaisesRegex(ValueError, "different scoring"):
            comparison.deltas(dict(protocol="one"), dict(protocol="other"))

    def test_complete_capture_is_consistent(self):
        rows = list(inventory())
        self.assertEqual(len(study.inventory(rows)), 84)
        for field, bad in (("modules", {"core":"changed"}), ("renderer", "other"),
                           ("glb", {"model":"wrong"}), ("exit_status", 1), ("frames", {})):
            with self.subTest(field=field):
                copy = deepcopy(rows)
                copy[-1][field] = bad
                with self.assertRaises(ValueError):
                    study.inventory(copy)

    def test_recorded_camera_and_lights(self):
        source, height, joints, optics = cameras()

        def validate(entry):
            cap.check_shot(entry, "body", "softbox", height, joints, optics)

        validate(source)
        for key, value in [("sharp", 4.001), ("position", [0., .85, 4.]),
                           ("fov", 25), ("roll", 1), ("focus", [.01, .85, 0])]:
            with self.subTest(key=key):
                changed = deepcopy(source)
                changed["result"]["optical"][key] = value
                with self.assertRaises(ValueError):
                    validate(changed)
        for key, value in [("sky", {}), ("exposure", 2), ("aim", [0, 0, 0]), ("lensRadiusM", 0)]:
            changed = deepcopy(source)
            changed["result"]["photograph"][key] = value
            with self.assertRaises(ValueError):
                validate(changed)
        changed = deepcopy(source)
        changed["result"]["lights"][1]["at"][0] += .1
        with self.assertRaisesRegex(ValueError, "lamp"):
            validate(changed)

    def test_closest_intersection_on_sensor_axis(self):
        face = np.array([[-1., -.5, 0.], [0., .5, 0.], [1., -.5, 0.]])
        points = np.vstack([face, face+[0., 0., 1.], face+[0., 0., 4.]])
        faces = np.arange(9).reshape(3, 3)
        for ordered in (faces, faces[::-1, ::-1]):
            self.assertEqual(cap.autofocus(points, ordered, [0., 0., 3.], [0., 0., 0.]), 2.)
        self.assertEqual(cap.autofocus(points, faces, [3., 0., 3.], [3., 0., 0.]), 3.)

    def test_offline_readback(self):
        source, *_ = cameras()
        result = source["result"]
        z = result["optical"]["position"][2]
        f = 12 / math.tan(math.radians(13))
        q = math.sqrt(.5)
        exposure = dict(quaternion_wxyz=[q,q,0,0], position_m=[0., -z, .85], focus_m=4.,
                        focal_mm=f, f_stop=f/7, power=[math.pi * p["lux"] * np.dot(p["at"], p["at"])
                                                      for p in result["lights"]])
        m.check_camera(exposure, result)
        for field, wrong in (("quaternion_wxyz", [1.,0.,0.,0.]), ("power", [1.]),
                             ("position_m", [0., 0., 0.]), ("f_stop", 2.8), ("focus_m", 5.)):
            with self.assertRaises(ValueError):
                m.check_camera({**exposure, field: wrong}, result)


if __name__ == "__main__":
    unittest.main()
