"""Controls for the studio film reader. Run python3 -B scripts/test_film.py."""
import unittest

import numpy as np

from check_film import changes, check_manifest, compare, regions, statistics, temporal


def recorded():
    return dict(film=dict(count=5, fps=10, start=3, end=3.5, video="film.mp4", shutter=180),
                shots=[dict(file=f"{i:05d}.png", shot=dict(time=3+i/10, open=.05),
                            result=dict(time=3+i/10, errors=[], taken=dict(seconds=1.),
                                        executed=dict(missing=[], features={
                                            "shadows": dict(requested=True, ran=True)})))
                       for i in range(5)])


class Film(unittest.TestCase):
    def test_unchanged_exposure_and_local_flash(self):
        boxes = regions(["left=0,0,24,32", "right=24,0,24,32"], 48, 32)
        image = np.full((32, 48), 144., dtype=np.float32)
        pulse = image.copy()
        pulse[:, :24] += 5
        metrics = temporal(image, pulse, image, boxes)
        for name in ("block_y8", "residual_y8"):
            self.assertEqual(metrics["left"][name], 5.)
            self.assertEqual(metrics["right"][name], 0.)
        self.assertEqual(metrics["left"]["motion_px"], 0.)
        self.assertEqual(metrics["frame"]["endpoints_y8"], 0.)

    def test_texture_moves_and_a_pulse_does_not_move_it(self):
        y, x = np.mgrid[:80, :96]
        image = (120+41*np.sin(x/4)+33*np.cos(y/7+x/13)).astype(np.float32)
        boxes = regions(["patch=24,24,48,32"], 96, 80)
        for advance in (-4, 0, 4):
            a = np.roll(image, -advance, axis=1)
            b = np.roll(image, advance, axis=1)
            for flash in (0, 7):
                row = temporal(a, image+flash, b, boxes)["patch"]
                self.assertAlmostEqual(row["motion_px"], abs(advance), places=4)
                self.assertAlmostEqual(row["residual_y8"], flash, places=4)
                self.assertEqual(row["blocks"], 24)
                if advance and not flash:
                    self.assertGreater(row["fixed_y8"], 1.)

    def test_region_bounds_and_channel_arithmetic(self):
        for arg in ("frame=1,2,8,8", "eye=9,2,8,8", "eye=-1,0,9,9", "eye=0,0,7,8", "ear=0,0,8"):
            with self.assertRaises(ValueError):
                regions([arg], 16, 16)
        a = np.zeros((16, 16, 3), dtype=np.uint8)
        b = a.copy()
        b[8:] = 255
        boxes = regions(["rest=0,0,16,8", "step=0,8,16,8"], 16, 16)
        for start, end in ((a, b), (b, a)):
            row = compare(start, end, boxes)
            self.assertEqual(row["rest"], 0.)
            self.assertEqual(row["step"], 255.)
        self.assertEqual(statistics([1, 12, 4])["peak_index"], 2)

    def test_drop_repeat_missing_pass_and_bad_time(self):
        check_manifest(recorded(), 10, .5)
        for edit in (lambda r: r["shots"].pop(2),
                     lambda r: r["shots"][2].update(file="00001.png"),
                     lambda r: r["shots"][1]["result"].update(time=3.104),
                     lambda r: r["shots"][2]["shot"].update(open=.1),
                     lambda r: r["shots"][3]["result"]["executed"]["features"]["shadows"].update(ran=False),
                     lambda r: r["shots"][4]["result"]["executed"].update(missing=["shadow"]),
                     lambda r: r["film"].update(end=3.4)):
            with self.subTest(edit=edit):
                value = recorded()
                edit(value)
                with self.assertRaises(ValueError):
                    check_manifest(value, 10, .5)

    def test_recovery_repeats_the_immediately_preceding_frame(self):
        value = recorded()
        for i, shot in enumerate(value["shots"]):
            shot["sha256"] = f"{i:064x}"
        good = dict(frame=3, time=3.3, reason="GPU_CANVAS_DEVICE_LOST",
                    repeat="00002.png", sha256=value["shots"][2]["sha256"])
        value["film"]["recoveries"] = [good]
        check_manifest(value, 10, .5)
        for entries in ([good, good], [dict(good, frame=0)], [dict(good, frame=5)],
                        [dict(good, time=3.2)], [dict(good, repeat="00003.png")],
                        [dict(good, sha256=value["shots"][1]["sha256"])],
                        [dict(good, reason="missing surface")]):
            with self.subTest(recoveries=entries):
                value["film"]["recoveries"] = entries
                with self.assertRaises(ValueError):
                    check_manifest(value, 10, .5)

    def test_repeated_video_or_original_fails_independently(self):
        old = dict(original="one", video="two")
        for key in old:
            failures = []
            now = dict(original="three", video="four")
            now[key] = old[key]
            changes(old, now, True, 9, failures)
            self.assertEqual(failures, [f"repeated {key} at 9"])
        failures = []
        changes(old, old, False, 9, failures)
        self.assertEqual(failures, [])


if __name__ == "__main__":
    unittest.main()
