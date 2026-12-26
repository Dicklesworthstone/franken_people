"""Area, density and calibrated silhouette controls for the head turn study."""
from concurrent.futures import ThreadPoolExecutor
from contextlib import redirect_stderr
from copy import deepcopy
from hashlib import sha256
from io import BytesIO, StringIO
import json
from pathlib import Path
import sys
import unittest

import numpy as np
from PIL import Image

from check_hairline import Groom, band_areas, instant, transition
from check_hair_outline import _boundary, between_samples, edges, outline, project, spans, trace_outline
from study_files import read
from study_hair import (CLIP, HEIGHT, WIDTH, check_photographs, check_timeline,
                        checked_export, collect, frame_errors, publication, rgb_blocks)


class CollectionTests(unittest.TestCase):
    def test_parallel_failures_preserve_later_results_in_order(self):
        failures = {}
        with ThreadPoolExecutor(2) as pool:
            jobs = {name: pool.submit(json.loads, data) for name, data in (
                ("first", "1"), ("broken", "{"), ("second", "2"), ("truncated", "["),
                ("third", "3"))}
            with redirect_stderr(StringIO()) as log:
                results = collect(jobs, "cases", failures)
        self.assertEqual(list(results.items()), [("first", 1), ("second", 2), ("third", 3)])
        self.assertEqual(list(failures), ["cases/broken", "cases/truncated"])
        for label, error in failures.items():
            self.assertIn(f"{label} failed {error}", log.getvalue())

    def test_a_file_alone_cannot_replace_a_failed_export(self):
        with self.assertRaisesRegex(ValueError, "missing checked export"):
            checked_export(CLIP.parent, {}, CLIP.name)
        entry = dict(file=CLIP.name, sha256=sha256(CLIP.read_bytes()).hexdigest())
        self.assertEqual(checked_export(CLIP.parent, {"turn": entry}, "turn"), CLIP)
        with self.assertRaisesRegex(ValueError, "changed turn"):
            checked_export(CLIP.parent, {"turn": dict(entry, sha256="0"*64)}, "turn")


class PhotographTests(unittest.TestCase):
    @staticmethod
    def frame(mark=None, size=(WIDTH, HEIGHT), alpha=255, compression=6):
        image = Image.new("RGBA", size, (0, 0, 0, alpha))
        if mark:
            image.putpixel(mark, (1, 0, 0, alpha))
        stream = BytesIO()
        image.save(stream, "PNG", compress_level=compression)
        raw = stream.getvalue()
        return "sample.png", raw, sha256(raw).hexdigest()

    def test_check_the_image_even_when_the_capture_hash_matches(self):
        a, b = self.frame((1, 1)), self.frame((2, 1))
        check_photographs([a, a, b])
        for reason, damage in (("blank", self.frame()),
                               ("transparent", self.frame((1, 1), alpha=0)),
                               ("dimensions", self.frame((1, 1), size=(HEIGHT, WIDTH))),
                               ("changed", (a[0], a[1], b[2])),
                               ("invalid PNG", (a[0], a[1][:24], sha256(a[1][:24]).hexdigest()))):
            with self.subTest(reason=reason), self.assertRaisesRegex(ValueError, reason):
                check_photographs([a, damage, b])

    def test_reencoding_a_frozen_view_does_not_make_a_turn(self):
        a, b = self.frame((2, 1)), self.frame((2, 1), compression=1)
        self.assertNotEqual(a[2], b[2])
        with self.assertRaisesRegex(ValueError, "same pixels"):
            check_photographs([a, b])

    def test_film_follows_the_source_through_turns_and_holds(self):
        keys = read(CLIP)["keys"]
        values = [*range(6), *([5] * 5), *range(4, -4, -1), *([-3] * 5)]
        source = [np.array([v * 128], dtype=np.int32) for v in values]
        near = [x + 63 for x in source]
        proof = frame_errors(source, near, keys)
        self.assertEqual(proof["moving_steps"], 13)
        self.assertEqual(proof["minimum_step_rms_rgb8"], 2.)
        self.assertEqual(proof["frame_rms_rgb8"], [63/64] * 24)
        for bad in (near[:7] + [source[7] + 64] + near[8:], near[::-1], near[1:] + near[:1]):
            with self.assertRaisesRegex(ValueError, "differs from photograph"):
                frame_errors(source, bad, keys)
        with self.assertRaisesRegex(ValueError, "incomplete"):
            frame_errors(source, near[:-1], keys)
        with self.assertRaisesRegex(ValueError, "no measurable"):
            frame_errors(source[:2] + source[1:2] + source[3:], near, keys)

    def test_film_compares_all_channels_without_overflow(self):
        white = rgb_blocks(bytes([255]) * (WIDTH * HEIGHT * 3))
        self.assertEqual(white.shape, (HEIGHT // 8, WIDTH // 8, 3))
        self.assertEqual(white.dtype, np.int32)
        self.assertTrue((white == 64 * 255).all())
        black = np.zeros_like(white)
        cases = [black, white] * 12
        exact = frame_errors(cases, cases, read(CLIP)["keys"])
        self.assertEqual(exact["minimum_step_rms_rgb8"], 255.)
        self.assertEqual(exact["frame_rms_rgb8"], [0.] * 24)
        red = white.copy()
        red[..., 0] = 0
        with self.assertRaisesRegex(ValueError, "photograph at 1"):
            frame_errors(cases, [black, red] * 12, read(CLIP)["keys"])

    def test_decoded_film_uses_the_recorded_shutter_times(self):
        stream = dict(codec_type="video", time_base="1/10240", duration_ts=24576)
        frames = [dict(width=WIDTH, height=HEIGHT, best_effort_timestamp=i * 1024) for i in range(24)]
        good = dict(streams=[stream], frames=frames)
        check_timeline(good)
        for bad in (dict(good, streams=[stream, stream]),
                    dict(good, streams=[dict(stream, duration_ts=24575)]),
                    dict(good, frames=frames[:-1]),
                    dict(good, frames=frames[:6] + frames[5:6] + frames[7:]),
                    dict(good, frames=frames[:-1] + [dict(frames[-1], height=HEIGHT-1)])):
            with self.assertRaises(ValueError):
                check_timeline(bad)


class NapeTests(unittest.TestCase):
    def test_bands_clip_both_sides_and_ignore_the_front(self):
        quad = np.array([[-40, -2, -20], [40, -2, -20], [40, 2, -20], [-40, 2, -20]], float)
        points = np.vstack((quad, quad + [0, 0, 40]))
        faces = np.array([[0, 1, 2], [0, 2, 3], [4, 5, 6], [4, 6, 7]])
        grid = np.arange(-3, 4)
        for f in (faces, faces[:, ::-1]):
            np.testing.assert_allclose(band_areas(points, f, grid), [0, 60, 60, 60, 60, 0])
        with self.assertRaisesRegex(ValueError, "no skin"):
            band_areas(points, faces[-2:], grid)

    def test_sloping_triangle_crosses_the_rear_plane(self):
        # The part behind Z=-15 is a similar triangle, half the height.
        points = np.array([[0, 0, -16], [3, 2, -14], [0, 2, -14]], float)
        area = band_areas(points, np.array([[0, 1, 2]]), np.array([0., .5, 1., 2.]))
        np.testing.assert_allclose(area, 3*np.sqrt(2)*np.array([1/16, 3/16, 0.]))

    def test_full_transition_and_a_sharp_edge(self):
        grid = np.arange(-42., 41., 2.)
        y = (grid[:-1] + grid[1:])/2
        area = 140 + y
        for span in (6., 22.):
            t = np.clip((y+18)/span, 0, 1)
            values = area * (1.5*t**2 - t**3)
            result = transition(values, area, grid)
            self.assertAlmostEqual(result["span_mm"], span)
            self.assertAlmostEqual(result["start_mm"], -18.)
            self.assertEqual(result["under_15_mm"], span == 6.)
        with self.assertRaisesRegex(ValueError, "no roots"):
            transition(np.zeros(len(y)), area, grid)

    def test_a_bound_or_a_flat_plateau_cannot_establish_a_width(self):
        grid = np.arange(-42., 41., 2.)
        y = (grid[:-1] + grid[1:])/2
        area = 140 + y
        t = np.clip((y+18)/72, 0, 1)
        broad = transition(area * (1.5*t**2 - t**3), area, grid)
        flat = transition(area * .5, area, grid)
        self.assertAlmostEqual(broad["active_bounds"]["span_mm"], 52.)
        self.assertLess(flat["fit_rank"], 3)
        for result in (broad, flat):
            self.assertTrue(result["converged"])
            self.assertGreater(result["peak_per_mm2"], 0)
            self.assertIsNone(result["span_mm"])
            self.assertIsNone(result["under_15_mm"])

    def test_report_extra_fine_roots_even_when_the_main_cut_tapers(self):
        grid = np.arange(-42., 41., 2.)
        counts = np.r_[np.zeros(10), np.arange(11)*10, np.full(20, 100)]
        area = np.full_like(counts, 200.)
        base = transition(counts, area, grid)
        counts[12:15] += 300
        edge = transition(counts, area, grid)
        self.assertGreater(base["span_mm"], 15)
        self.assertGreater(edge["peak_per_mm2"], 3*base["peak_per_mm2"])
        self.assertEqual(base["upper_mean_per_mm2"], edge["upper_mean_per_mm2"])
        if not edge["converged"]:
            self.assertIsNone(edge["span_mm"])
            self.assertIsNone(edge["under_15_mm"])


class OutlineTests(unittest.TestCase):
    def test_crossing_the_band_between_samples_keeps_the_review_flag(self):
        # Two 7 px ribbons with a gap too small to contain a sample.
        # The face ends well inside both.
        def panel(a, b, top, bottom):
            return [[a, top, 0.], [b, top, 0.], [a, bottom, 0.], [b, bottom, 0.]]

        camera = dict(focus=[0, 0, 0], position=[0, 0, 1], fov=90, roll=0)
        gap = 1 / 4096
        face = np.array(panel(-.9, .9, .4, -.4))
        hair = np.array(panel(-.7, 0., .8, .7) + panel(gap/10, .7, .8, .7))
        faces = np.array([[0, 1, 2], [2, 1, 3]])
        surface = (face, faces), (hair, np.vstack([faces, faces+4])), np.array([0, 0, 1, 1])
        result = outline(surface, camera, 20, 20)
        self.assertIn("top", result["inspect_over_10_mm"])
        self.assertIn("top", result["multiple_over_10_mm"])
        for field in ("longest", "longest_multiple"):
            line = result["sides"]["top"][field]
            self.assertEqual(line["samples"], 14)
            between = line["between_samples"]
            self.assertTrue(between["ruled_out"])
            self.assertNotIn("profile", between)
            self.assertEqual(between["axis"], 0)
            self.assertIsNone(between["protruding"])
            self.assertAlmostEqual(between["no_support"]["widest_px"], gap)
            self.assertAlmostEqual(between["no_support"]["from_px"], 10.)

    def test_chord_clips_sloping_triangles_in_all_four_directions(self):
        for sign in (1, -1):
            for axis in (0, 1):
                def at(x, offset):
                    y = sign*(3 + x/2 + offset)
                    return [x, y] if axis == 0 else [y, x]

                chord = dict(start_px=at(.5, 0), end_px=at(4.5, 0))
                base = [at(0., .5), at(5., .5), at(0., 2.)]
                limit = [at(1., -.5), at(2., -.5), at(2., .5)]
                peak = [at(2.25, 0.), at(2., -1.), at(1.75, 0.)]
                triangles = np.arange(9).reshape(-1, 3)
                vertices = np.array(base + limit + peak)
                exact = between_samples(vertices, triangles[:2], axis, sign, chord)
                self.assertFalse(exact["ruled_out"])
                self.assertIsNone(exact["protruding"])
                self.assertIsNone(exact["no_support"])
                proof = between_samples(vertices, triangles, axis, sign, chord)
                self.assertTrue(proof["ruled_out"])
                self.assertEqual(proof["protruding"], dict(total_px=.25, widest_px=.25,
                                                           from_px=1.875, to_px=2.125))

    def test_strips_can_change_depth_without_a_step_in_the_picture(self):
        # The two outside edges cross at x=2. The sloping edge and
        # its reciprocal depth vary linearly with screen x.
        chord = dict(start_px=[0., 0.], end_px=[4., 0.], strip_ids=[1, 2])
        vertices = np.array([[0., 0., 1.], [4., .5, 3.], [2., 1., 1.],
                             [0., .5, 1.], [4., 0., 1.], [2., 1., 1.]])
        faces = np.array([[0, 1, 2], [3, 4, 5]])
        skin = vertices, faces[:0]
        trace = trace_outline(skin, (vertices, faces), [1, 2], 0, 1, chord)
        self.assertEqual(trace["max_step_px"], 0.)
        self.assertEqual(trace["max_depth_step_mm"], 500.)
        self.assertEqual(trace["extra_strips"], [])
        self.assertEqual(trace["pieces"], [
            dict(strip=1, from_px=0., to_px=2., offset_px=[0., .25], depth_m=[1., .5]),
            dict(strip=2, from_px=2., to_px=4., offset_px=[.25, 0.], depth_m=[1., 1.])])
        reverse = trace_outline(skin, (vertices, faces[::-1, ::-1]), [2, 1], 0, 1, chord)
        self.assertEqual(trace, reverse)

    def test_short_occluders_and_skin_ties_between_samples(self):
        for axis in (0, 1):
            for sign in (-1, 1):
                def point(x, y, z=1.):
                    return [sign*y, x, z] if axis else [x, sign*y, z]

                chord = dict(start_px=point(0., 0.)[:2], end_px=point(3., 0.)[:2], strip_ids=[3])
                delta = 1 / 4096
                face = np.array([[0, 1, 2]])
                skin = np.array([point(2., 0.), point(2.+delta, 0.), point(2., 1.)]), face
                main = [point(0., 0.), point(3., 0.), point(3., 1.)]
                fine = [point(1., -.5), point(1.+delta, -.5), point(1., 0.)]
                hair = np.array(main+fine), np.vstack([face, face+3])
                trace = trace_outline(skin, hair, [3, 7], axis, sign, chord)
                self.assertEqual([p["strip"] for p in trace["pieces"]], [3, 7, 3, None, 3])
                self.assertEqual(trace["pieces"][1]["offset_px"], [-.5*sign]*2)
                self.assertEqual(trace["extra_strips"], [7])
                self.assertEqual(trace["skin_px"], delta)
                self.assertEqual(trace["max_step_px"], .5)
                self.assertEqual(trace["max_depth_step_mm"], 0.)
                with self.assertRaisesRegex(ValueError, "gap in supported outline"):
                    trace_outline(skin, (hair[0], hair[1][1:]), [7], axis, sign, chord)

    def test_coincident_edges_prefer_the_nearer_strip_then_lower_id(self):
        chord = dict(start_px=[1., 0.], end_px=[3., 0.], strip_ids=[7, 4])
        fixed = np.array([[0., 0., 2.], [4., 0., 2.], [0., 2., 2.]])
        moving = fixed.copy()
        moving[:2, 2] = [3., 1.]
        triangles = np.arange(9).reshape(-1, 3)
        skin = fixed, triangles[:0]
        hair = np.vstack([fixed, moving, fixed]), triangles
        trace = trace_outline(skin, hair, [9, 7, 4], 0, 1, chord)
        self.assertEqual([(p["strip"], p["from_px"]) for p in trace["pieces"]], [(7, 1.), (4, 2.)])
        self.assertEqual(trace["max_depth_step_mm"], 0.)

    def test_count_each_uncovered_interval_once(self):
        chord = dict(start_px=[0., 0.], end_px=[8., 0.])
        block = np.array([[0., 0.], [2., 0.], [0., 2.]])
        vertices = np.vstack([block, block+[1., 0.], block+[4., 0.]])
        triangles = np.arange(9).reshape(-1, 3)
        gaps = between_samples(vertices, triangles, 0, 1, chord)["no_support"]
        self.assertEqual(gaps, dict(total_px=3., widest_px=2., from_px=6., to_px=8.))

    def test_interior_triangle_can_still_win_on_its_last_scan(self):
        # The wide triangle is hidden on all scans. Shorten the last
        # covering strip and the wide triangle must win on scan 2.
        small = np.array([[0., 0., 1.], [1., 0., 1.], [1., 1., 1.]])
        rows = [small + [x, y, 0] for x in range(3) for y in (0, 8)]
        points = np.vstack([*rows, small*[3, 1, 1] + [0, 4, 0]])
        triangles = np.arange(21).reshape(7, 3)
        np.testing.assert_array_equal(_boundary(points, triangles, 0, 3), np.arange(6))
        points[16:18, 0] = 2.5
        line, _, owners = edges(points, triangles, 0, 3, np.arange(7))
        np.testing.assert_array_equal(owners, [[0, 2, 4], [1, 3, 6]])
        self.assertAlmostEqual(-line[1, 2], 4+2.5/3)

    def test_intersection_matches_every_edge_including_ties_and_unseen_scans(self):
        # A separate scalar sweep, with neither rejection nor chunking.
        rng = np.random.default_rng(419)
        for size in (1, 2, 3, 7, 8, 9, 31, 32, 33):
            points = rng.integers(-4, size+5, (180, 3)).astype(float) + .5
            points[:, 2] = np.abs(points[:, 2])
            points[-3:] = points[:3]
            triangles = np.arange(len(points)).reshape(-1, 3)
            ids = np.arange(len(triangles))[::-1]
            for axis in (0, 1):
                nearest = [[(np.inf, 0., -1)]*size for _ in range(2)]
                for tri, owner in zip(triangles, ids, strict=True):
                    for i, j in zip(tri, np.roll(tri, 1), strict=True):
                        a, b = sorted((points[i], points[j]), key=lambda p: p[axis])
                        for k in range(size):
                            if not a[axis] <= k+.5 < b[axis]:
                                continue
                            u = (k+.5-a[axis]) / (b[axis]-a[axis])
                            p = a + u*(b-a)
                            for side, sign in enumerate((1, -1)):
                                winner = (sign*p[1-axis], -p[2], owner)
                                nearest[side][k] = min(nearest[side][k], winner)
                result = edges(points, triangles, axis, size, ids)
                value, negative, order = np.asarray(nearest).transpose(2, 0, 1)
                for actual, expected in zip(result, (value, -negative, order), strict=True):
                    np.testing.assert_array_equal(actual, expected)

    def test_reject_only_triangles_strictly_between_witnesses(self):
        points = np.array([[0., 0., 1.], [1., 0., 1.], [1., 1., 1.]])
        stack = np.vstack([points + [0, y, 0] for y in (0, 3, 6, 6)])
        triangles = np.arange(len(stack)).reshape(-1, 3)
        ids = np.array([0, 1, 3, 2])
        np.testing.assert_array_equal(_boundary(stack, triangles, 0, 1), [0, 2, 3])
        _, _, owners = edges(stack, triangles, 0, 1, ids)
        np.testing.assert_array_equal(owners, [[0], [2]])
        line, depth, owners = edges(stack + [4, 0, 0], triangles, 0, 2, ids)
        self.assertTrue(np.isposinf(line).all())
        self.assertTrue((depth == 0).all() and (owners == -1).all())

    def test_exposure_uses_the_bracketing_glb_keys(self):
        times = (np.arange(73) / 30).astype(np.float32)
        self.assertEqual(instant(times, 0.), (0, 0.))
        self.assertEqual(instant(times, times[-1]), (72, 0.))
        # Rounded 0.1 is late and rounded 0.7 is early.
        for time, expected in [(.1, 2), (.7, 21)]:
            key, fraction = instant(times, time)
            self.assertEqual(key, expected)
            self.assertTrue(0 < fraction < 1)
            a, b = map(float, times[key:key+2])
            self.assertAlmostEqual(a + fraction*(b-a), time)
        for t in (-.1, 2.5, np.nan):
            with self.assertRaisesRegex(ValueError, "outside"):
                instant(times, t)
        for bad in ([], [0., 0.], [0., np.nan], [0., 1., .5]):
            with self.assertRaisesRegex(ValueError, "clock"):
                instant(bad, 0.)

    def test_shorter_crossing_survives_a_longer_single_strand(self):
        x = np.ones(25)
        visible = np.ones(25, dtype=bool)
        visible[17] = False
        owners = np.zeros(25, dtype=int)
        owners[17] = -1
        owners[18:] = 3
        owners[20:22] = 8
        row = spans(x, x, visible, .002, 1, owners)
        self.assertEqual(row["longest"]["distinct_strips"], 1)
        self.assertAlmostEqual(row["longest"]["span_mm"], 32.)
        other = row["longest_multiple"]
        self.assertAlmostEqual(other["span_mm"], 12.)
        self.assertEqual(other["start_px"], [1., 18.5])
        self.assertEqual(other["strip_ids"], [3, 3, 8, 8, 3, 3, 3])
        self.assertEqual(other["strip_changes"], 2)
        owners[20:22] = 3
        self.assertIsNone(spans(x, x, visible, .002, 0, owners)["longest_multiple"])
        visible[17] = True
        with self.assertRaisesRegex(ValueError, "missing strip"):
            spans(x, x, visible, .002, 0, owners)

    def test_projection_inverse_depth_and_clipped_neck(self):
        camera = dict(focus=[0, 0, 0], position=[0, 0, 1], fov=90, roll=0)
        projected, step = project(np.array([[0, 0, 0], [.5, 1, -1]]), camera, 200, 100)
        np.testing.assert_allclose(projected, [[100, 50, 1], [112.5, 25, .5]])
        self.assertAlmostEqual(step, .02)
        with self.assertRaisesRegex(ValueError, "behind"):
            project(np.array([[0., 0., 2.]]), camera, 200, 100)
        triangle = np.array([[0, -1, 1], [6, -1, 1], [0, 5, .5]], float)
        extent, inverse, _ = edges(triangle, np.array([[0, 1, 2]]), 1, 3)
        np.testing.assert_allclose(extent, [[0, 0, 0], [-4.5, -3.5, -2.5]])
        np.testing.assert_allclose(inverse, [[.875, 19/24, 17/24]]*2)

    def test_strip_at_the_near_edge_survives_triangle_order_and_chunk_boundaries(self):
        tri = np.array([[0., 0., 1.], [0., 5., 1.], [4., 5., 1.]])
        points = np.vstack((tri, tri+[0, 0, 1], tri+[0, 0, 1]))
        indices = np.repeat(np.arange(9).reshape(3, 3), [32768, 1, 1], axis=0)
        ids = np.repeat([0, 2, 1], [32768, 1, 1])
        for step in (1, -1):
            _, inverse, owners = edges(points, indices[::step], 1, 6, ids[::step])
            np.testing.assert_array_equal(owners, [[1]*5 + [-1]]*2)
            np.testing.assert_allclose(inverse, [[2]*5 + [0]]*2)

    def test_straight_chord_stops_at_a_gap_bend_or_jump(self):
        a = np.full(22, 7.)
        inv = np.full_like(a, 2.)
        mask = np.ones(len(a), bool)
        def probe():
            return spans(a, inv, mask, .002, 1)["longest"]
        first = probe()
        self.assertEqual(first["samples"], 22)
        self.assertAlmostEqual(first["span_mm"], 21.)
        self.assertEqual(first["start_px"], [7., .5])
        self.assertEqual(first["end_px"], [7., 21.5])
        mask[10] = False
        self.assertAlmostEqual(probe()["span_mm"], 10.)
        mask[10] = True
        a[11:] = 12.
        self.assertAlmostEqual(probe()["span_mm"], 10.)
        a[:] = 7.
        a[10] += .6
        self.assertLess(probe()["span_mm"], 21.)
        # The nearest point sets the scale, even if it is between both ends.
        a[10] = 7.
        inv[10] = 3.
        self.assertAlmostEqual(probe()["span_mm"], 14.)

    def test_skin_in_front_of_the_outline_and_long_exposed_side(self):
        camera = dict(focus=[0, 0, 0], position=[0, 0, 1], fov=90, roll=0)
        def square(dx):
            p = .001*np.array([[-10, -10, 0], [10, -10, 0], [10, 10, 0], [-10, 10, 0]], float)
            return p+[dx, 0, 0], np.array([[0, 1, 2], [2, 3, 0]])
        with self.assertRaisesRegex(ValueError, "no outer"):
            outline((square(0), square(0), np.zeros(2, int)), camera, 2000, 2000)
        row = outline((square(0), square(.005), np.zeros(2, int)), camera, 2000, 2000)
        self.assertEqual(row["inspect_over_10_mm"], ["right"])
        self.assertEqual(row["multiple_over_10_mm"], [])
        self.assertAlmostEqual(row["sides"]["right"]["longest"]["span_mm"], 19.)
        proof = row["sides"]["right"]["longest"]["between_samples"]
        self.assertFalse(proof["ruled_out"])
        self.assertEqual(proof["profile"]["skin_px"], 0.)
        self.assertEqual(proof["profile"]["max_step_px"], 0.)
        self.assertEqual(row["sides"]["right"]["longest"]["strip_ids"], [0]*20)
        self.assertIn('"span_mm"', json.dumps(row, allow_nan=False))


def check_receipts(path):
    """Change one field at a time in the receipt for a real 26-year-old bob."""
    groom = Groom(path)
    original = read(path.with_suffix(".log"))
    publication(original, path, groom, 26)
    for detail, field, value, reason in (
        ("artifact", "published", False, "wrong portrait"),
        ("artifact", "sha256", "0"*64, "wrong portrait"),
        ("person", "id", "another person", "different fit"),
        ("appearance", "hair", "crop", "different fit"),
        ("playback", "inherited_evidence", True, "different fit"),
        ("motion", "samples", 72, "incomplete turn"),
    ):
        report = deepcopy(original)
        report["data"][detail][field] = value
        try:
            publication(report, path, groom, 26)
        except ValueError as err:
            if reason not in str(err):
                raise
        else:
            raise AssertionError(f"accepted changed {field}")
        print(json.dumps(dict(file=path.name, sha256=groom.sha, damage=field, rejected=True)), flush=True)


if __name__ == "__main__":
    if len(sys.argv) == 2 and sys.argv[1].endswith(".glb"):
        check_receipts(Path(sys.argv[1]))
    else:
        unittest.main()
