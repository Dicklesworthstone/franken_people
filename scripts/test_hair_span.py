"""Exercise the sliding endpoints, occlusion and depth rules on synthetic edges."""
from copy import deepcopy
from fractions import Fraction
from math import radians, tan
import unittest

import numpy as np

from check_hair_outline import _Edge, spans
from check_hair_span import (HALF, HEIGHT, SIDES, WIDTH, _endpoints, additional_view,
                             capture_width, check_aim, inspect, search)


def piece(owner, start, stop, left=0, right=0, near=1, far=1):
    """Heights and reciprocal depths at the two projected ends."""
    a, b = Fraction(start), Fraction(stop)
    slope, rate = Fraction(right-left)/(b-a), Fraction(far-near)/(b-a)
    return a, b, _Edge(slope, left-slope*a, rate, near-rate*a, owner)


class SlidingEnds(unittest.TestCase):
    def test_only_sliding_endpoints_can_show_the_full_width(self):
        profile = [piece(0, 0, 5), piece(1, 5, Fraction(41, 4))]
        x = np.arange(10) + .5
        # Use an exactly representable camera pitch for both searches.
        sampled = spans(x*0, np.ones_like(x), x > 0, 1/1024, 0, (x >= 5).astype(int))
        self.assertEqual(sampled["longest_multiple"]["span_mm"], 9*1000/1024)
        scale = Fraction(1000, 1024)
        x, y, depth, square = _endpoints(profile, scale)
        self.assertEqual((x, y), (0, Fraction(41, 4)))
        self.assertEqual(depth, 1)
        self.assertEqual(square, ((y-x)*scale)**2)
        self.assertGreater(square, 100)

    def test_exactly_ten_does_not_exceed_the_limit(self):
        self.assertIsNone(_endpoints([piece(0, 0, 2), piece(1, 2, 10)], Fraction(1)))

    def test_both_sides_of_a_step_must_fit(self):
        # Both deviations equal half a pixel only if the step bisects the chord.
        left = piece(0, 0, 5)
        right = piece(1, 5, 11, 1, 1)
        x, y, _, square = _endpoints([left, right], Fraction(1))
        self.assertEqual((x+y)/2, 5)
        self.assertGreater(square, 100)
        earlier = Fraction(19, 4)
        self.assertIsNone(_endpoints([piece(0, 0, earlier), piece(1, earlier, 11, 1, 1)], Fraction(1)))

    def test_exact_diagonal_whose_end_is_never_a_bisection_midpoint(self):
        # The changes at 5 and 15 force slope -1 and intercept zero.
        # The two end pieces meet that line at 5/3 and 18.
        pieces = [piece(0, 0, 5, Fraction(-1, 4), Fraction(-9, 2)),
                  piece(1, 5, 15, Fraction(-9, 2), Fraction(-31, 2)),
                  piece(2, 15, 20, Fraction(-31, 2), Fraction(-59, 3))]
        x, y, _, square = _endpoints(pieces, Fraction(1), budget=1)
        self.assertEqual((x, y), (Fraction(5, 3), 18))
        self.assertEqual(square, 2*(y-x)**2)

    def test_excluded_end_is_not_a_second_strip(self):
        # The shallow end would fit alone, but even the shortest
        # positive interval of the steep edge breaks one of the bounds.
        pieces = [piece(0, 0, 12, -24, 0), piece(1, 12, 24, HALF, HALF)]
        self.assertIsNone(_endpoints(pieces, Fraction(1)))

    def test_uncertain_pair_does_not_hide_a_later_example(self):
        first = [piece(0, 0, 11), piece(1, 11, 12, far=2)]
        with self.assertRaisesRegex(ValueError, "inconclusive"):
            search(first, {0, 1}, 1/1024, 0, 1, 0, budget=1)
        other = [piece(1, 20, 29), piece(0, 29, 36)]
        result = search(first+other, {0, 1}, 1/1024, 0, 1, 0, budget=1)
        self.assertGreaterEqual(result["start_px"][0], 20)
        self.assertEqual(result["strip_ids"], [0, 1])

    def test_nearest_limit_can_be_between_every_sample(self):
        # The larger inverse depth is on just one side of a narrow inner piece.
        end = Fraction(51, 10)
        before, after = piece(0, 0, 5), piece(0, end, 11)
        for near, far in ((1, 2), (2, 1)):
            self.assertIsNone(_endpoints([before, piece(1, 5, end, near=near, far=far), after], Fraction(1)))
        self.assertIsNotNone(_endpoints([before, piece(1, 5, end), after], Fraction(1)))

    def test_shortening_the_end_changes_the_closest_depth(self):
        left, right = piece(0, 0, 7), piece(1, 7, 14, far=Fraction(3, 2))
        # A full length starting at zero is too short at that depth.
        self.assertIsNone(_endpoints([left, right], Fraction(1)))
        # A short steep bend at the very tip need not be included.
        pieces = [piece(0, 0, 11), piece(1, 11, 12, far=2)]
        with self.assertRaisesRegex(ValueError, "inconclusive"):
            _endpoints(pieces, Fraction(1), budget=1)
        x, y, nearest, square = _endpoints(pieces, Fraction(1))
        self.assertTrue(11 < y < 12)
        self.assertEqual(nearest, 1/(y-10))
        self.assertEqual(square, ((y-x)*nearest)**2)

    def test_dominant_axis_includes_diagonals(self):
        diagonal = [piece(0, 0, 4, 0, 4), piece(1, 4, 8, 4, 8)]
        self.assertEqual(_endpoints(diagonal, Fraction(1))[3], 128)
        for sign in (-1, 1):
            steep = [piece(0, 0, 4, 0, sign*5), piece(1, 4, 8, sign*5, sign*10)]
            self.assertIsNone(_endpoints(steep, Fraction(1)))

    def test_owner_must_contribute_positive_width(self):
        base = piece(0, 0, 20)
        for profile in ([base], [base, piece(0, 20, 21)], [base, piece(1, 21, 22)],
                        [base, piece(1, 20, 22, 2, 2)], [base, piece(None, 20, 22)]):
            self.assertIsNone(search(profile, {0, 1}, .001, 0, 1, 0))

    def test_interior_bound_at_half_a_pixel_is_inclusive(self):
        pieces = [piece(0, 0, 6, 0, HALF), piece(1, 6, 12, HALF, 0)]
        self.assertIsNotNone(_endpoints(pieces, Fraction(1)))

    def test_smaller_window_within_a_curved_run(self):
        pieces = [piece(0, 0, 10, 6, 0), piece(0, 10, 16), piece(1, 16, 22), piece(0, 22, 27, 0, 8)]
        result = search(pieces, {0, 1}, .001, 1, -1, Fraction(-123))
        self.assertGreater(result["span_mm"], 10)
        self.assertLessEqual(result["deviation_px"], .5)
        self.assertLess(result["end_px"][1], 27)
        self.assertEqual(result["strip_ids"], [0, 1])


CAMERA = dict(position=[0., 0., 0.], focus=[0., 0., -1.], roll=0, fov=17)


def scene(side, occlusion=None):
    axis, sign = SIDES[side]
    step = 2*tan(radians(CAMERA["fov"]/2))/HEIGHT

    def surface(rows):
        vertices, triangles = [], []
        for start, end, height in rows:
            i = len(vertices)
            for u, v in ((start, height), (end, height), (start, height+5*sign)):
                x, y = (u, v) if axis == 0 else (v, u)
                vertices.append([(x-WIDTH/2)*step, (HEIGHT/2-y)*step, -1.])
            triangles.append([i, i+1, i+2])
        return np.array(vertices), np.array(triangles)

    hair = [(300, 312, 290), (312, 325, 290)]
    skin = [(300, 325, 290+8*sign)]
    if occlusion == "hair":
        hair.append((310.1, 310.2, 290-sign))
    if occlusion == "skin":
        skin.append((310.1, 310.2, 290))
    return surface(skin), surface(hair), np.arange(len(hair))


class ProjectedStrips(unittest.TestCase):
    def test_all_four_directions(self):
        for side, (axis, _) in SIDES.items():
            with self.subTest(side=side):
                row = inspect(scene(side), CAMERA, side, [0, 1])
                self.assertEqual(row["axis"], axis)
                self.assertEqual(row["strip_ids"], [0, 1])
                self.assertEqual(row["start_px"][1-axis], 290)
                self.assertEqual(row["end_px"][1-axis], 290)
                self.assertEqual(row["deviation_px"], 0)
                self.assertEqual(row["nearest_depth_m"], 1)

    def test_unselected_hair_or_tied_skin_between_centres(self):
        for side in SIDES:
            for owner in ("hair", "skin"):
                with self.subTest(side=side, owner=owner):
                    self.assertIsNone(inspect(scene(side, owner), CAMERA, side, [0, 1]))

    def test_horizontal_padding_keeps_the_pixel_grid_and_world_length(self):
        for side in SIDES:
            fixed = inspect(scene(side), CAMERA, side, [0, 1])
            wider = inspect(scene(side), CAMERA, side, [0, 1], width=WIDTH+32)
            for key in ("start_px", "end_px"):
                self.assertEqual(wider[key], [fixed[key][0]+16, fixed[key][1]])
            self.assertEqual(fixed["span_mm"], wider["span_mm"])

    def test_clipped_neighbour_invalidates_the_whole_view(self):
        skin, (vertices, faces), owners = scene("top", "hair")
        vertices[-3:, 0] -= 315 * 2*tan(radians(8.5))/HEIGHT
        surfaces = skin, (vertices, faces), owners
        with self.assertRaisesRegex(ValueError, "leaves the picture"):
            inspect(surfaces, CAMERA, "top", [0, 1])
        self.assertIsNotNone(inspect(surfaces, CAMERA, "top", [0, 1], width=WIDTH+32))

    def test_capture_width_only_allows_symmetric_padding_on_extra_views(self):
        for w, h, extra in [(640, 640, True), (639, 608, True), (641, 608, True),
                            (672., 608, True), (672, 608, False)]:
            with self.subTest(w=w, h=h, extra=extra), self.assertRaisesRegex(ValueError, "viewport"):
                capture_width(dict(width=w, height=h), extra=extra)
        self.assertEqual(capture_width(dict(width=672, height=608), extra=True), 672)

    def test_missing_and_duplicate_ids(self):
        for ids in ([], [1], [1, 1], [-1, 1], [1, 2]):
            with self.assertRaisesRegex(ValueError, "strip"):
                inspect(scene("left"), CAMERA, "left", ids)


class ExtraExposures(unittest.TestCase):
    def setUp(self):
        self.rest = np.array([[.0321, 1.6, 0.], [-.0321, 1.6, 0.]])
        self.eyes = self.rest + [.06, 0., -.02]
        focus = [.06, 1.577, -.071]
        radius = .164*1.28/tan(radians(8.5))
        cam = dict(focus=focus, position=[.06-radius, 1.577, -.071], mm=.001, fov=17, roll=0, sharp=1.27)
        light = dict(aim=[0, 1.5, 0], sky=dict(lux=.98), stage=False, camera=None, exposure=2.6,
                     reachM=.25, lensRadiusM=.0035, bounce=16)
        self.sequence = dict(photograph=deepcopy(light), lights=["key"], height_m=.32)
        features = {key: dict(ran=True) for key in ("scattering", "shadows")}
        owner = dict(implementationOwner="rust-wasm-f3d-runtime", enabled=True, initialized=True, wasmCalls=1)
        self.result = dict(optical=cam, photograph=dict(light, count=48), rust=owner, height=.32, lights=["key"],
                           preset="studio", setup="portrait", view="head", clay=False, time=.65, errors=[],
                           executed=dict(missing=[], features=features))
        self.key = dict(view="head", elevation=0, azimuth=-90, scale=1.28, roll=0, fov=17, time=0)
        self.movie = dict(fps=20, start=0, end=2.4, count=48, shutter=0, keys=[self.key])
        self.shot = dict(file="00013.png", sha256="0"*64, shot=dict(time=.65, open=0), result=self.result)
        self.meta = dict(warnings=[], film=self.movie, shots=[None]*48)
        self.meta["shots"][13] = self.shot

    def test_half_frame_and_moving_camera(self):
        view = additional_view(self.meta, self.sequence, True, 13, 2.4)
        self.assertEqual(view["time_s"], .65)
        self.assertEqual(view["angle_deg"], -90)
        check_aim(view, True, self.rest, self.eyes)
        with self.assertRaisesRegex(ValueError, "posed eyes"):
            check_aim(view, True, self.rest, self.rest)

    def test_interleaved_still_uses_the_closer_camera(self):
        self.result.update(time=0)
        self.result["photograph"]["count"] = 64
        self.result["optical"].update(focus=[0., 1.577, -.051], position=[.164*1.12/tan(radians(8.5)), 1.577, -.051])
        self.shot.update(shot=dict(self.key, azimuth=90, scale=1.12), file="000-head.png")
        view = additional_view(dict(warnings=[], shots=[self.shot]), self.sequence, False, 0, 2.4)
        check_aim(view, False, self.rest, self.rest)
        with self.assertRaisesRegex(ValueError, "posed eyes"):
            check_aim(view, True, self.rest, self.rest)

    def test_changed_aim_range_or_subject_scale(self):
        view = additional_view(self.meta, self.sequence, True, 13, 2.4)
        for name in ("focus", "position", "mm"):
            other = deepcopy(view)
            if name == "mm":
                other["camera"]["mm"] *= 1.01
            else:
                other["camera"][name][0] += .0001
            with self.subTest(field=name), self.assertRaisesRegex(ValueError, "posed eyes"):
                check_aim(other, True, self.rest, self.eyes)

    def test_incomplete_turn_wrong_time_or_open_shutter(self):
        for index in (-1, 48):
            with self.assertRaisesRegex(ValueError, "index"):
                additional_view(self.meta, self.sequence, True, index, 2.4)
        for change in (dict(count=47), dict(end=2.3), dict(fps=10), dict(shutter=180),
                       dict(keys=[self.key]*2), dict(start=.1)):
            with self.subTest(change=change), self.assertRaisesRegex(ValueError, "complete turn"):
                additional_view(dict(self.meta, film=dict(self.movie, **change)), self.sequence, True, 13, 2.4)
        self.shot["shot"]["open"] = .01
        with self.assertRaisesRegex(ValueError, "film instant"):
            additional_view(self.meta, self.sequence, True, 13, 2.4)
        self.shot["shot"].update(open=0, time=.6)
        with self.assertRaisesRegex(ValueError, "film instant"):
            additional_view(self.meta, self.sequence, True, 13, 2.4)

    def test_reject_changed_view_light_or_missing_pass(self):
        for where, field, value in ((self.key, "azimuth", 90), (self.key, "scale", 1.12),
                                    (self.result, "time", .6), (self.result, "lights", ["back"]),
                                    (self.result["photograph"], "count", 1), (self.result["photograph"], "exposure", 3),
                                    (self.result["executed"], "missing", ["shadows"]), (self.meta, "warnings", ["failed"])):
            with self.subTest(field=field):
                previous = where[field]
                where[field] = value
                with self.assertRaises(ValueError):
                    additional_view(self.meta, self.sequence, True, 13, 2.4)
                where[field] = previous


if __name__ == "__main__":
    unittest.main()
