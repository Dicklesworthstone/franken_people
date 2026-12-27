"""Area, density and calibrated silhouette controls for the head turn study."""
from concurrent.futures import ThreadPoolExecutor
from contextlib import redirect_stderr
from copy import copy, deepcopy
from hashlib import sha256
from io import BytesIO, StringIO
import json
from pathlib import Path
import sys
import unittest

import numpy as np
from PIL import Image

from check_motion_surface import Export
from check_hairline import (Groom, band_areas, changed_strips, check_hair_attributes,
                            check_tint, compare_crop, crop_strips, instant, skin_tint, transition)
from check_hair_outline import (_boundary, _outer_faces, _unbroken, between_samples, edges,
                                outline, project, spans, trace_outline)
from study_files import read
from study_hair import (CLIP, HEIGHT, WIDTH, check_photographs, check_studio, check_timeline,
                        checked_export, collect, frame_errors, portrait_lighting, publication, review_frame, rgb_blocks)


class SkinTintTests(unittest.TestCase):
    def setUp(self):
        # The first three points belong to the face. A texture cut doubles
        # the first point, which also belongs to the left ear.
        self.points = np.array([[1, 0, 0], [-1, 0, 0], [1, 0, 0],
                                [2, 0, 0], [1, 0, 0], [-1, 0, 0], [-2, 0, 0]])
        self.rgb = np.full((len(self.points), 3), 0.5)

    def check(self):
        check_tint(self.points, self.rgb[:3], self.rgb[3:5], self.rgb[5:])

    def test_only_copies_of_the_same_point_need_the_same_colour(self):
        self.rgb[[0, 2, 4], 1] = 0.4
        self.rgb[[3, 6], 0] = [0.6, 0.7]
        self.check()

    def test_texture_cut_and_each_ear_keep_the_same_tint(self):
        for i in (0, 1, 2, 4, 5):
            self.rgb[i, 2] = np.nextafter(0.5, 1.)
            with self.assertRaisesRegex(ValueError, "different skin tint"):
                self.check()
            self.rgb[i, 2] = 0.5

    def test_both_ears_must_share_points_with_the_face(self):
        for i, name in ((4, "pinna_L"), (5, "pinna_R")):
            self.points[i, 1] = 1
            with self.assertRaisesRegex(ValueError, name):
                self.check()
            self.points[i, 1] = 0

    def test_tint_is_ordered_by_point_across_split_draws(self):
        self.rgb[[0, 2, 4], 0] = 0.1
        self.rgb[3, 0] = 0.8
        expected = [6, 1, 0, 3]
        for order in ([0, 1, 2], [1, 0], [2, 1, 2, 0, 0]):
            index = list(order) + [3, 4, 5, 6]
            xyz, tint = check_tint(self.points[index], self.rgb[order], self.rgb[3:5], self.rgb[5:])
            np.testing.assert_array_equal(xyz, self.points[expected])
            np.testing.assert_array_equal(tint, self.rgb[expected])

    def test_nonfinite_point_cannot_supply_a_tint(self):
        points = self.points.astype(float)
        points[3, 1] = np.nan
        with self.assertRaisesRegex(ValueError, "invalid skin point"):
            check_tint(points, self.rgb[:3], self.rgb[3:5], self.rgb[5:])

    def test_each_strip_join_repeats_the_two_endpoints(self):
        np.testing.assert_array_equal(crop_strips(np.array([0]), 4), [0, 1, 2, 3])
        joined = crop_strips(np.array([0, 4, 10]), 14)
        np.testing.assert_array_equal(joined, [0, 1, 2, 3, 3, 4, 4, 5, 6, 7, 8, 9, 9, 10, 10, 11, 12, 13])

    def test_nonfinite_tint_is_invalid_even_off_the_seam(self):
        self.rgb[6, 0] = np.nan
        with self.assertRaisesRegex(ValueError, "invalid skin tint"):
            self.check()


class PigmentTests(unittest.TestCase):
    def setUp(self):
        # Two scalp ribbons of different lengths, followed by a brow.
        self.first, self.stop = np.array([0, 4]), 10
        self.base = {"POSITION": np.zeros((14, 3)), "NORMAL": np.tile([0., 1., 0.], (14, 1)),
                     "WEIGHTS_0": np.tile([65535, 0, 0, 0], (14, 1)).astype(np.uint16),
                     "JOINTS_0": np.zeros((14, 4), np.uint8),
                     "COLOR_0": np.full((14, 4), 65535, np.uint16)}
        self.other = deepcopy(self.base)

    def count(self):
        return changed_strips(self.first, self.stop, self.base, self.other)

    def test_only_count_changed_scalp_strips_once(self):
        self.other["COLOR_0"][10:, 0] = 0
        with self.assertRaisesRegex(ValueError, "no scalp colour"):
            self.count()
        self.other["COLOR_0"][[4, 9], 1] = 0
        self.assertEqual(self.count(), 1)
        self.other["COLOR_0"][3, 2] = 0
        self.assertEqual(self.count(), 2)

    def test_opacity_cannot_stand_in_for_pigment_or_change_alongside_it(self):
        self.other["COLOR_0"][0, 3] = 0
        with self.assertRaisesRegex(ValueError, "opaque"):
            self.count()
        self.other["COLOR_0"][0, 0] = 0
        with self.assertRaisesRegex(ValueError, "opaque"):
            self.count()

    def test_tone_control_preserves_normals(self):
        self.other["COLOR_0"][0, 0] = 0
        self.other["NORMAL"][0] *= -1
        with self.assertRaisesRegex(ValueError, "different hair NORMAL"):
            self.count()

    def test_control_requires_the_same_vertex_encoding(self):
        attr = {"POSITION": 0, "NORMAL": 1, "WEIGHTS_0": 2, "JOINTS_0": 3, "COLOR_0": 4}
        fields = [dict(componentType=5126, type="VEC3", count=14),
                  dict(componentType=5126, type="VEC3", count=14),
                  dict(componentType=5123, type="VEC4", count=14, normalized=True),
                  dict(componentType=5121, type="VEC4", count=14),
                  dict(componentType=5123, type="VEC4", count=14, normalized=True)]
        check_hair_attributes(attr, fields)
        for name, field, bad in (("COLOR_0", "normalized", False), ("COLOR_0", "count", 1),
                                 ("COLOR_0", "type", "VEC3"), ("COLOR_0", "componentType", 5121),
                                 ("NORMAL", "normalized", True), ("WEIGHTS_0", "normalized", False)):
            damaged = deepcopy(fields)
            damaged[attr[name]][field] = bad
            with self.subTest(name=name, field=field), self.assertRaises(ValueError):
                check_hair_attributes(attr, damaged)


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


class PortraitLightingTests(unittest.TestCase):
    @staticmethod
    def shot(name, samples, sharp):
        photo = dict(aim=[0., 1.5, -.02], reachM=.25, sky=dict(lux=.98), exposure=2.6,
                     lensRadiusM=.0035, stage=False, camera=None, count=samples, bounce=16)
        return dict(file=name, result=dict(lights=[dict(lux=4.45)], height=.32,
                                          optical=dict(sharp=sharp), photograph=photo))

    def test_focus_and_sample_counts_are_separate_from_lighting(self):
        first = self.shot("front", 64, 1.4)
        stills = portrait_lighting([first, self.shot("back", 64, 1.42)])
        film = portrait_lighting([self.shot("turn", 48, 1.39)])
        self.assertEqual(stills["height_m"], .32)
        self.assertEqual(stills["photograph"]["aim"], [0., 1.5, -.02])
        self.assertEqual(stills["photograph"]["reachM"], .25)
        self.assertNotIn("count", stills["photograph"])
        self.assertEqual(first["result"]["photograph"]["count"], 64)
        check_studio(dict(stills, renderer="a"), dict(film, renderer="a"))

    def test_same_lamps_can_move_when_the_hair_changes(self):
        first = self.shot("front", 64, 1.4)
        stills = dict(portrait_lighting([first]), renderer="a")
        for field, value in (("aim", [0., 1.5, -.01996]), ("reachM", .25002),
                             ("exposure", 2.7), ("lensRadiusM", .004), ("sky", dict(lux=1.))):
            with self.subTest(field=field):
                other = deepcopy(first)
                other["file"] = "back"
                other["result"]["photograph"][field] = value
                with self.assertRaisesRegex(ValueError, "lighting at back"):
                    portrait_lighting([first, other])
                other["result"]["photograph"]["count"] = 48
                film = dict(portrait_lighting([other]), renderer="a")
                with self.assertRaisesRegex(ValueError, "between stills and film"):
                    check_studio(stills, film)
        for field, value in (("height", .321), ("lights", [dict(lux=4.46)])):
            with self.subTest(field=field):
                other = self.shot("side", 64, 1.4)
                other["result"][field] = value
                with self.assertRaisesRegex(ValueError, "lighting at side"):
                    portrait_lighting([first, other])

    def test_invalid_settings_fail_even_when_repeated(self):
        for field, value in (("aim", [0., 1.]), ("aim", [False, 1., 2.]),
                             ("aim", [0., 1., float("nan")]), ("reachM", float("inf")),
                             ("lensRadiusM", -1.), ("exposure", 0.), ("stage", True),
                             ("camera", dict(iso=800)), ("diagnostic", "cornea-key")):
            with self.subTest(field=field):
                broken = self.shot("a", 64, 1.4)
                broken["result"]["photograph"][field] = value
                with self.assertRaises(ValueError):
                    portrait_lighting([broken, deepcopy(broken)])
        with self.assertRaisesRegex(ValueError, "invalid portrait exposure"):
            portrait_lighting([self.shot("unfocused", 64, 0.)])


class ReviewTests(unittest.TestCase):
    def test_keep_a_shorter_visible_warning_and_a_sampled_only_side(self):
        sample = dict(start_px=[20., 1.], end_px=[41., 1.], span_mm=20.)
        pieces = [dict(strip=s, from_px=a, to_px=b, depth_m=[d, d], offset_px=[0., 0.])
                  for s, a, b, d in ((2, 28., 33.1, 1.), (6, 33.1, 33.2, 1.007), (2, 33.2, 41., 1.))]
        profile = dict(pieces=pieces, extra_strips=[6], max_depth_step_mm=7.)
        visible = dict(start_px=[28., 1.], end_px=[41., 1.], span_mm=12., between_samples=dict(profile=profile))
        sides = dict(top=dict(longest=sample, visible_multiple=visible),
                     left=dict(longest=sample, visible_multiple=None))
        frame = dict(file="000-head.png", angle_deg=0, time_s=0., samples=64, bounce=16, features=[],
                     camera={}, sha256="0"*64, outline=dict(sides=sides, inspect_over_10_mm=["top", "left"]))
        lines = review_frame(frame)["sides"]
        self.assertEqual(lines["top"], dict(start=[28., 1.], end=[41., 1.], mm=12., sampled_mm=20.,
                                             strips=2, depth_step=7., pieces=pieces, extra_strips=[6],
                                             sample=dict(start=[20., 1.], end=[41., 1.])))
        self.assertEqual(lines["left"], dict(start=[20., 1.], end=[41., 1.], mm=20., sampled_mm=20.))
        frame["outline"]["inspect_over_10_mm"] = []
        self.assertEqual(review_frame(frame)["sides"], {})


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
        self.assertNotIn("top", result["visible_multiple_over_10_mm"])
        top = result["sides"]["top"]
        self.assertIsNone(top["visible_multiple"])
        self.assertEqual(top["multiple_checked"], top["multiple_candidates"])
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

    def test_subpixel_skin_and_gap_leave_a_shorter_line_with_two_new_ends(self):
        # At 2 mm per pixel the sampled line spans 50 mm. Skin ties
        # between scans at 8, and a gap between strips straddles 20.
        camera = dict(focus=[0, 0, 0], position=[0, 0, .064], fov=90, roll=0)
        faces = np.array([[0, 1, 2], [2, 1, 3]])
        for axis, sides in enumerate((("top", "bottom"), ("left", "right"))):
            for sign, side in zip((1, -1), sides):
                def point(x, y):
                    a, b = (x-32)*.002, sign*(y-32)*.002
                    return [b, -a, 0.] if axis else [a, -b, 0.]

                def panel(a, b):
                    return [point(a, 10), point(b, 10), point(a, 11), point(b, 11)]

                skin = np.array(panel(7.875, 8.125)), faces
                hair = np.array(panel(4, 12) + panel(12, 19.875) + panel(20.125, 30))
                strips = hair, np.vstack([faces, faces+4, faces+8])
                result = outline((skin, strips, np.repeat(np.arange(3), 2)), camera, 64, 64)
                self.assertIn(side, result["multiple_over_10_mm"])
                self.assertIn(side, result["visible_multiple_over_10_mm"])
                row = result["sides"][side]
                first, best = row["longest_multiple"], row["visible_multiple"]
                self.assertAlmostEqual(first["span_mm"], 50.)
                self.assertAlmostEqual(first["between_samples"]["no_support"]["widest_px"], .25)
                self.assertGreater(row["multiple_checked"], 1)
                self.assertLess(row["multiple_checked"], row["multiple_candidates"])
                self.assertEqual((best["start_px"][axis], best["end_px"][axis]), (8.5, 19.5))
                self.assertAlmostEqual(best["span_mm"], 22.)
                self.assertEqual(best["strip_ids"], [0]*4 + [1]*8)
                self.assertEqual(best["between_samples"]["profile"]["skin_px"], 0.)

    def test_shared_profile_agrees_with_separate_clipping_of_every_sloping_chord(self):
        # Disjoint groups, touching half-pixel limits, a narrow peak,
        # a skin tie and an extra strip which wins only at one point.
        for axis in (0, 1):
            for sign in (1, -1):
                def point(x, offset=0., depth=1.):
                    y = sign*(4 + x/4 + offset)
                    return [y, x, depth] if axis else [x, y, depth]

                def edge(a, b, offset=0.):
                    return [point(a, offset), point(b, offset), point(a, 1.)]

                triangles = np.arange(21).reshape(-1, 3)
                skin = np.array(edge(3., 3.125)), triangles[:1]
                vertices = edge(0., 4.) + edge(4., 8.) + edge(10., 13.) + edge(13., 17.)
                vertices += edge(6., 6.125, -.75) + edge(11., 11.25, -.5)
                vertices += [point(2.5, 0., 2.), point(2., 1.), point(3., 1.)]
                hair = np.array(vertices), triangles
                ids = np.arange(len(triangles))
                limits, inverse, owners = edges(*hair, axis, 17, ids)
                k = int(sign < 0)
                pos = sign * limits[k]
                ranked = []
                spans(pos, inverse[k], np.isfinite(pos), .006, axis, owners[k], ranked=ranked)
                ordered = sorted(ranked, key=lambda r: -r[0])
                winners = []
                for _, i, j in ordered:
                    chord = dict(start_px=point(i+.5)[:2], end_px=point(j+.5)[:2],
                                 strip_ids=owners[k, i:j+1].tolist())
                    proof = between_samples(*hair, axis, sign, chord)
                    if proof["ruled_out"]:
                        winners.append(False)
                        continue
                    trace = trace_outline(skin, hair, ids, axis, sign, chord)
                    strips = {p["strip"] for p in trace["pieces"]}
                    winners.append(None not in strips and len(strips) > 1)
                self.assertIn(True, winners)
                self.assertIn(False, winners)
                # Remove earlier successes in turn so every rejection
                # and every possible winner affects the comparison.
                for start in range(len(ordered)):
                    choices = ordered[start:]
                    rank = next((n for n, ok in enumerate(winners[start:]) if ok), len(choices))
                    expected = choices[rank] if rank < len(choices) else None
                    self.assertEqual(_unbroken(pos, axis, sign, (skin, hair), ids, choices),
                                     (expected, rank))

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

    def test_outer_faces_keep_ties_and_a_sliver_between_covering_triangles(self):
        def face(a, b, y):
            return [[a, y], [b, y], [a, y+.125]]

        # The first two strips together cover the third one. They
        # only tie with the fourth. Reversing the input changes neither.
        triangles = np.arange(12).reshape(-1, 3)
        for axis in (0, 1):
            for sign in (1, -1):
                for start in (2., np.nextafter(2., 3.)):
                    points = np.array(face(0., 2., 0.) + face(start, 4., 0.)
                                      + face(0., 4., .25) + face(0., 4., .125))
                    points[:, 1] *= sign
                    if axis:
                        points = points[:, ::-1]
                    for order in (np.arange(4), np.arange(3, -1, -1)):
                        kept = _outer_faces(points, triangles, order, axis, sign, .5, 3.5)
                        expected = order[order != 2] if start == 2. else order
                        np.testing.assert_array_equal(kept, expected)

        # A chord can start just before a float32 vertex. Clipping
        # in float32 would round away the interval on its left.
        points = np.array(face(2., 4., 0.) + face(0., 4., .25), dtype=np.float32)
        kept = _outer_faces(points, triangles[:2], np.arange(2), 0, 1, np.nextafter(2., 0.), 3.5)
        np.testing.assert_array_equal(kept, [0, 1])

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

    def test_exactly_ten_mm_and_a_point_contact_do_not_qualify(self):
        owners = np.array([0, 0, 1, 0, 0, 0])
        ranked = []
        inv = np.ones(6)
        visible = np.ones(6, dtype=bool)
        result = spans(np.zeros(6), inv, visible, .002, 0, owners, ranked=ranked)
        self.assertEqual(result["longest_multiple"]["span_mm"], 10.)
        self.assertEqual(ranked, [])

        # Strip 1 is closer at the middle sample, but it touches the
        # straight edge only there. Strip 0 owns all positive widths.
        vertices = np.array([[0., 0., 1.], [6., 0., 1.], [0., 1., 1.],
                             [2., 1., 2.], [2.5, 0., 2.], [3., 1., 2.]])
        faces = np.arange(6).reshape(-1, 3)
        hair = vertices, faces
        skin = vertices, faces[:0]
        ids = np.arange(2)
        line, depth, strips = edges(*hair, 0, 6, ids)
        np.testing.assert_array_equal(strips[0], owners)
        spans(line[0], depth[0], visible, .012, 0, owners, ranked=ranked)
        self.assertGreater(len(ranked), 1)
        self.assertEqual(_unbroken(line[0], 0, 1, (skin, hair), ids, ranked), (None, len(ranked)))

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


def check_crop(turn_path, still_path):
    """Compare two real layouts and damage one field in each part of the still."""
    turn = Groom(turn_path)
    still = Export(still_path, shared_meshes=("face", "pinna_L", "pinna_R"))
    result = compare_crop(turn, still)
    print(json.dumps(result), flush=True)
    draws = {m["name"]: m["primitives"][0] for m in still.doc["meshes"]}
    for name, field, reason in (
        ("face_moving_left", "COLOR_0", "different skin tint"),
        ("face_moving_right", "COLOR_0", "different skin tint"),
        ("pinna_L", "COLOR_0", "different skin tint"),
        ("pinna_R", "COLOR_0", "different skin tint"),
        ("hair", "indices", "different crop strips"),
        ("brows", "indices", "different brow triangles"),
        ("hair", "COLOR_0", "different crop COLOR_0"),
        ("brows", "POSITION", "different brows POSITION"),
    ):
        draw = draws[name]
        index = draw[field] if field == "indices" else draw["attributes"][field]
        item = still.doc["accessors"][index]
        view = still.doc["bufferViews"][item["bufferView"]]
        # Damage the low byte of one component in the base accessor, never a morph target.
        offset = still.start + view.get("byteOffset", 0) + item.get("byteOffset", 0)
        broken = copy(still)
        broken.blob = bytearray(still.blob)
        broken.blob[offset] ^= 1
        try:
            compare_crop(turn, broken)
        except ValueError as err:
            if reason not in str(err):
                raise
        else:
            raise AssertionError(f"accepted a change to {name} {field}")
        print(json.dumps(dict(file=still_path.name, sha256=result["still_sha256"],
                              damage=f"{name} {field}", rejected=True)), flush=True)
    if compare_crop(turn, still) != result:
        raise AssertionError("changed the control crop")


def check_ear_tint(path, groom):
    """Damage one copy of a real scalp point in each ear's colour buffer."""
    model = groom.model
    draws = {m["name"]: m["primitives"][0]["attributes"] for m in model.doc["meshes"]}
    fields = model.doc["accessors"]
    face = fields[draws["face"]["POSITION"]]["count"]
    _, first, ids = np.unique(model.vertices, axis=0, return_index=True, return_inverse=True)
    same = first[ids.ravel()]
    start = face
    for name in ("pinna_L", "pinna_R"):
        rgb = fields[draws[name]["COLOR_0"]]
        end = start + rgb["count"]
        shared = np.flatnonzero(same[start:end] < face)
        i = int(shared[len(shared)//2])
        view = model.doc["bufferViews"][rgb["bufferView"]]
        offset = model.start + view.get("byteOffset", 0) + rgb.get("byteOffset", 0)
        data = bytearray(model.blob)
        data[offset + 12*i] ^= 1  # One bit of the red float, little endian.
        broken = copy(model)
        broken.blob = data
        try:
            skin_tint(broken)
        except ValueError as err:
            if "different skin tint at a shared point" not in str(err):
                raise
        else:
            raise AssertionError(f"accepted split tint on {name}")
        print(json.dumps(dict(file=path.name, sha256=groom.sha, damage=name+" tint",
                              vertex=i, face_vertex=int(same[start+i]), rejected=True)), flush=True)
        start = end


def check_tone_motion(base, path):
    """Keep the actual colours of the second bob and damage one part of its rig."""
    pair = Groom(path)
    base.pigment(pair)
    model, head = pair.model, pair.head

    def reject(name, changed, reason):
        damaged = copy(pair)
        damaged.model = changed
        try:
            base.pigment(damaged)
        except ValueError as err:
            if reason not in str(err):
                raise
        else:
            raise AssertionError(f"accepted a change to {name}")
        print(json.dumps(dict(file=path.name, sha256=pair.sha, damage=name, rejected=True)), flush=True)

    shifted = copy(model)
    shifted.nodes = deepcopy(model.nodes)
    shifted.nodes[head]["translation"][0] += .001
    reject("head offset", shifted, "different joint frame")

    detached = copy(model)
    detached.nodes = deepcopy(model.nodes)
    neck = model.parents[head]
    detached.nodes[neck]["children"].remove(head)
    detached.nodes[model.parents[neck]]["children"].append(head)
    reject("head parent", detached, "different joint frame")

    rebound = copy(model)
    rebound.indices = model.indices.copy()
    vertex = np.flatnonzero(model.indices[:, 0] == head)[0]
    rebound.indices[vertex, 0] = neck
    reject("head binding", rebound, "different head binding")

    split = copy(model)
    first, = deepcopy(model.doc["animations"])
    second = dict(first, channels=[first["channels"].pop()])
    split.doc = dict(model.doc, animations=[first, second])
    reject("split turn", split, "expected a single turn")
    base.pigment(pair)


def check_receipts(path, comparison=None):
    """Damage copies of the published bob and its receipt."""
    groom = Groom(path)
    original = read(path.with_suffix(".log"))
    publication(original, path, groom, 26)
    check_ear_tint(path, groom)
    if comparison is not None:
        check_tone_motion(groom, comparison)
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
    if len(sys.argv) == 4 and sys.argv[1] == "--crop":
        check_crop(Path(sys.argv[2]), Path(sys.argv[3]))
    elif len(sys.argv) in (2, 3) and all(name.endswith(".glb") for name in sys.argv[1:]):
        check_receipts(*map(Path, sys.argv[1:]))
    else:
        unittest.main()
