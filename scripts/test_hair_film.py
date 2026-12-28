"""Sampling and colour fidelity checks for the extra studio turns."""
from hashlib import sha256
from pathlib import Path
import unittest

import numpy as np

from check_hair_film import blocks, compare, encode, moving_steps, squared
from study_files import read
from study_hair import CLIP, HEIGHT, WIDTH, frame_errors, rgb_blocks


SIZE = (16, 8)
KEYS = read(CLIP)["keys"]


def image(value):
    return bytes([value]) * (SIZE[0] * SIZE[1] * 3)


def result(pngs, movie, *, exact=False, fps=20):
    originals = [blocks(p, SIZE) for p in pngs]
    steps = moving_steps(originals, KEYS, fps)
    hashes = [sha256(p).hexdigest() for p in pngs]
    return compare(originals, steps, hashes, iter(movie), SIZE, exact=exact)


class HairFilm(unittest.TestCase):
    def test_original_ten_fps_uses_the_study_scale_and_threshold(self):
        images = [image(i*4) for i in range(24)]
        movie = images.copy()
        movie[5] = image(21)
        measured = result(images, movie, fps=10)
        expected = frame_errors([blocks(p, SIZE) for p in images], [blocks(p, SIZE) for p in movie], KEYS)
        for k, v in expected.items():
            self.assertEqual(measured[k], v)
        self.assertEqual(measured["exit_status"], 0)

    def test_twenty_fps_does_not_measure_speed_during_holds(self):
        images = [image(2*i) for i in range(11)] + [image(20)]*9
        images += [image(20+4*i) for i in range(17)] + [image(84)]*11
        self.assertEqual(len(images), 48)
        movie = images.copy()
        movie[19] = image(19)
        movie[-1] = image(85)
        m = result(images, movie)
        self.assertEqual(m["moving_steps"], 26)
        self.assertEqual(m["minimum_step_rms_rgb8"], 2.)
        self.assertEqual(m["over_or_at_half_step"], [19, 47])
        self.assertEqual(m["exit_status"], 1)

    def test_half_a_step_fails_at_equality(self):
        pngs = [image(4), image(12), image(20)]
        measured = result(pngs, [image(7), image(16), image(15)])
        self.assertEqual(measured["over_or_at_half_step"], [1, 2])
        self.assertEqual(measured["frame_rms_rgb8"], [3., 4., 5.])

    def test_swapped_pixels_inside_a_block_fail_the_archive(self):
        pixels = bytearray(image(20))
        pixels[0], pixels[3] = 0, 40
        pngs = [image(0), bytes(pixels), image(40)]
        movie = [image(0), image(20), image(40)]
        self.assertEqual(result(pngs, movie)["exit_status"], 0)
        r = result(pngs, movie, exact=True)
        self.assertEqual(r["over_or_at_half_step"], [])
        self.assertEqual(r["different_rgb"], [1])
        self.assertEqual(r["exit_status"], 1)
        self.assertEqual(result(pngs, pngs, exact=True)["exit_status"], 0)

    def test_small_motion_scales_the_error_even_at_a_different_time(self):
        pngs = [image(0), image(1), image(251), image(255)]
        self.assertEqual(result(pngs, pngs[:-1]+[image(254)])["over_or_at_half_step"], [3])

    def test_reordered_short_long_and_truncated_decodes(self):
        pngs = [image(0), image(20), image(44)]
        self.assertEqual(result(pngs, pngs[::-1])["over_or_at_half_step"], [0, 2])
        for broken in (pngs[:2], pngs+[pngs[0]], pngs[:2]+[pngs[2][:-1]]):
            with self.assertRaises(ValueError):
                result(pngs, broken)

    def test_zero_step_and_no_moving_exposures_fail(self):
        with self.assertRaisesRegex(ValueError, "no measurable step"):
            result([image(0), image(0), image(20)], [])
        with self.assertRaisesRegex(ValueError, "no measurable step"):
            moving_steps([blocks(image(i), SIZE) for i in range(2)], KEYS, 1)

    def test_large_differences_use_all_channels_and_all_extra_columns(self):
        for width in (WIDTH, WIDTH+32):
            size = (width, HEIGHT)
            raw = bytes([255])*(width*HEIGHT*3)
            bright = blocks(raw, size)
            if width == WIDTH:
                np.testing.assert_array_equal(bright, rgb_blocks(raw))
            dark = blocks(bytes(len(raw)), size)
            self.assertEqual(squared(dark, bright), 3 * (width//8) * (HEIGHT//8) * (64*255)**2)
            edge = blocks(raw[:-1]+b"\0", size)
            self.assertEqual(squared(edge, bright), 255**2)

    def test_pixels_cannot_be_dropped_to_make_complete_blocks(self):
        with self.assertRaisesRegex(ValueError, "complete 8"):
            blocks(bytes(642*608*3), (642, 608))

    def test_refuse_to_replace_an_existing_path_before_invoking_ffmpeg(self):
        with self.assertRaisesRegex(ValueError, "already exists"):
            encode(Path.cwd(), Path(__file__), 20, 1)


if __name__ == "__main__":
    unittest.main()
