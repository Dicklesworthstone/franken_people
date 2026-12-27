"""Small numerical and capture controls for study_hair_sampling. No renderer required."""
import copy
from pathlib import Path
import unittest

import numpy as np

import study_hair_sampling as study
from study_hair import check_timeline


class Sampling(unittest.TestCase):
    def test_reference_uses_five_subpixels_and_signed_channel_differences(self):
        blank = np.full((27, 27, 3), 100, np.uint8)
        full = blank.copy()
        full[3:24, 3:24, 2] -= 16
        full[:2, :2, 0] += 16
        full[:2, 3:6, 1] += 15
        full[0, 6, 0] -= 4
        full[0, 9, 1] -= 3
        full[0, 12:15, 1] += 16
        full[1, 12:14, 1] += 16
        target, regions = study.reference(full, blank)
        np.testing.assert_array_equal(regions["scalp"][0, :5], [False, False, False, False, True])
        np.testing.assert_array_equal(regions["edge"][0, :5], [True, True, True, False, False])
        self.assertTrue(regions["outside"][0, 3])
        self.assertTrue(regions["core"][4, 4])
        self.assertFalse(regions["core"][1, 1])
        np.testing.assert_array_equal(regions["scalp"].astype(int)+regions["edge"]+regions["outside"], 1)
        self.assertAlmostEqual(float(target[0, 0]), (4*103+5*100)/9, places=5)
        self.assertEqual(target[4, 4], 99)

    def test_change_uses_only_common_pixels_and_removes_reference_motion(self):
        masks = {"scalp": np.array([False, True, True])}
        old_masks = {"scalp": np.array([True, True, False])}
        old = {"live": np.array([0., 10., 255.])}
        new = {"live": np.array([255., 18., 0.])}
        before = np.array([0., 7., 255.])
        after = np.array([255., 14., 0.])
        first = study.compare(old, before, old_masks, None)["live"]["scalp"]
        self.assertEqual(set(first), {"error"})
        row = study.compare(new, after, masks, (old, before, old_masks))["live"]["scalp"]
        self.assertEqual(row["change"], dict(n=1, mean=8., mae=8.))
        self.assertEqual(row["excess"], dict(n=1, mean=1., mae=1.))
        with self.assertRaisesRegex(ValueError, "empty comparison"):
            study.compare(new, after, {"scalp": ~old_masks["scalp"]}, (old, before, old_masks))

    def test_hold_cannot_include_a_camera_move_or_previous_section(self):
        frames = []
        scores = dict(n=1, mae=3., mean=-3.)
        for i in range(study.COUNT):
            row = {"error": scores}
            if all(i != start for start, _ in study.PARTS.values()):
                row.update(change=scores, excess=scores)
            regions = dict.fromkeys(("scalp", "core", "edge", "outside"), row)
            frames.append(dict(camera="same", gpu_ms=dict(output=8, live=12),
                               scores=dict(output=regions, live=regions)))
        result = study.summarize(frames)
        self.assertEqual(result["near"]["output"]["scalp"]["change"]["frames"], 12)
        self.assertEqual(result["far"]["live"]["edge"]["error"]["frames"], 12)
        with self.assertRaisesRegex(ValueError, "missing far"):
            study.summarize(frames[:-1])
        frames[64]["camera"] = "changed"
        with self.assertRaisesRegex(ValueError, "camera moved"):
            study.summarize(frames)

    def test_frames_on_a_shared_volume(self):
        shots = [dict(file=f"{i:05}.png") for i in range(96)]
        paths = [Path(r["file"]) for r in shots]
        sidecars = [Path("._"+file.name) for file in paths]
        study.check_names(shots, reversed(paths+sidecars))
        for bad in (paths[1:]+sidecars, paths+[Path("00096.png")], paths+[Path("other.png")]):
            with self.assertRaisesRegex(ValueError, "unexpected frame files"):
                study.check_names(shots, bad)
        with self.assertRaisesRegex(ValueError, "reordered"):
            study.check_names(shots[::-1], paths)

    def test_rate_and_dimensions_belong_to_each_take(self):
        size = study.size("reference")
        self.assertEqual(size, (1920, 1824))
        frames = [dict(width=size[0], height=size[1], best_effort_timestamp=2*i) for i in range(96)]
        data = dict(streams=[dict(codec_type="video", time_base="1/48", duration_ts=192)], frames=frames)
        check_timeline(data, count=96, fps=24, size=size)
        with self.assertRaisesRegex(ValueError, "wrong film dimensions"):
            check_timeline(data, count=96, fps=24, size=study.size("live"))
        frames[50]["best_effort_timestamp"] -= 2
        with self.assertRaisesRegex(ValueError, "wrong film time"):
            check_timeline(data, count=96, fps=24, size=size)


class Capture(unittest.TestCase):
    def setUp(self):
        self.hair = dict(brows=4, lashes=364, scalp=1000)
        self.takes = {}
        for mode in study.MODES:
            factor = 2 if mode == "live" else 1
            w, h = study.size(mode)
            settings = dict(mode="live" if mode == "live" else "output", width=w*factor, height=h*factor, settle=3)
            features = {k: dict(ran=True) for k in ("shadows", "scattering", "environment")}
            executed = dict(missing=[], enhanced=True, gpuMs=1.5, features=features,
                            skinnedMeshes=27 if mode == "without" else 28, draws=1)
            rust = dict(initialized=True, wasmCalls=12, implementationOwner="rust-wasm-f3d-runtime")
            camera = dict(fov=26, roll=0, mm=.001, focus=[0, 1, 0], position=[0, 1, 1])
            data = dict(optical=camera, time=0, view="head", height=.37, preset="studio",
                        setup="window", lights=[[0, 1, 2]], clay=None, executed=executed, rust=rust,
                        errors=[], sampling=settings, fineHair=dict(strands=368, width=.001, pixel=.0008, version=1, samples=1))
            if mode == "without":
                data["hiddenScalpStrands"] = 1000
            self.takes[mode] = dict(file="00000.png", shot=dict(time=0, open=0), result=data)

    def read(self, takes):
        return study.paired({k: study.check_frame(v, k, 0, self.hair) for k, v in takes.items()})

    def test_changed_passes_hairs_and_resolution_are_refused(self):
        self.read(self.takes)
        for mode, route, value in [
            ("output", ("fineHair", "strands"), 370),
            ("live", ("fineHair", "samples"), 4),
            ("live", ("sampling", "width"), 640),
            ("live", ("sampling", "settle"), 1),
            ("live", ("rust", "wasmCalls"), 0),
            ("live", ("executed", "features", "shadows", "ran"), False),
            ("reference", ("executed", "gpuMs"), None),
            ("reference", ("setup",), "daylight"),
            ("without", ("lights",), [[1, 1, 2]]),
            ("without", ("hiddenScalpStrands",), 998),
            ("without", ("executed", "skinnedMeshes"), 28),
            ("without", ("fineHair", "width"), .002),
            ("without", ("optical", "fov"), 27),
            ("without", ("optical", "position"), [1, 1, 1]),
            ("live", ("optical", "focus"), [0, 1, float("nan")]),
        ]:
            changed = copy.deepcopy(self.takes)
            record = changed[mode]["result"]
            for step in route[:-1]:
                record = record[step]
            record[route[-1]] = value
            with self.subTest(mode=mode, route=route), self.assertRaises(ValueError):
                self.read(changed)


if __name__ == "__main__":
    unittest.main()
