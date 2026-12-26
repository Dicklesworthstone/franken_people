"""Analytic controls for the turn reader. Pass moving bob or ponytail GLBs to damage copies in memory."""
from hashlib import sha256
import json
from pathlib import Path
import sys
import unittest

import numpy as np

import check_hair_turn as turn
from check_hair_ears import pierce
from check_person import Fault, triangles


class HairTest(unittest.TestCase):
    def test_packed_scalp_retains_each_quad_and_skips_both_ends_of_a_break(self):
        original = np.array([[0, 1, 2], [2, 1, 3], [2, 3, 4], [4, 3, 5], [6, 7, 8], [8, 7, 9]])
        strip = np.array([0, 1, 2, 3, 4, 5, 5, 6, 6, 7, 8, 9], dtype="<u4")
        draw = {"mode": 5, "extras": {"part": "hair"}}
        np.testing.assert_array_equal(triangles(draw, strip), original)
        np.testing.assert_array_equal(triangles({}, original.astype("<u2")), original)
        with self.assertRaises(Fault):
            triangles({"mode": 5}, strip)
        with self.assertRaises(Fault):
            triangles({"mode": 6, "extras": draw["extras"]}, strip)

    def test_note_stays_with_a_retarget_and_changed_destination_is_refused(self):
        report = dict(fit_id="target", basis_sha256="basis", model="body", fps=30, duration_s=2.4,
                      samples=73, source=dict(fit_id="origin"), retargeted=True)
        meta = dict(id="target", shapeBasis="basis", model="body", playback=report, note="unverified")
        kept = turn.playback(meta, 73)
        self.assertEqual(kept["note"], "unverified")
        self.assertEqual(kept["playback"]["source"]["fit_id"], "origin")
        with self.assertRaisesRegex(ValueError, "clock"):
            turn.playback(meta, 72)
        with self.assertRaisesRegex(ValueError, "target"):
            turn.playback(dict(meta, id="origin"), 73)

    def test_non_contiguous_node_numbers_and_reordered_palette(self):
        # Nodes 1..3 can be mesh nodes, outside either joint list. Node
        # 5 follows node 4 but comes before it in the hair palette.
        points = np.array([[0., 1., 0.], [1., 2., 0.]])
        body = np.eye(4)[None]
        body[0, :3, 3] = [30., 40., 5.]
        half = np.sqrt(.5)
        links = [(4, 0, [1, 0, 0], [[0, 0, half, half]]), (5, 4, [3, 0, 0], [[0, 0, 0, 1]])]
        pose = turn.frame(body, links, [0, 5, 4], 0)
        j = np.array([[1, 2], [1, 0]])
        w = np.array([[.5, .5], [1., 0.]])
        np.testing.assert_allclose(turn.pose(points, j, w, pose), [[30, 41.5, 5], [29, 44, 5]])
        normals = np.array([[0., 1., 0.], [1., 0., 0.]])
        np.testing.assert_allclose(turn.pose(normals, j, w, pose, normals=True),
                                   [[-1, 0, 0], [0, 1, 0]], atol=1e-15)

    def test_interpolate_hair_locally_before_composing_the_chain(self):
        # Halfway through two quarter turns the second link points up.
        # Its base follows a circular arc about the first joint.
        body = np.eye(4)[None]
        body[0, :3, 3] = [30., 40., 5.]
        half = np.sqrt(.5)
        q = np.array([[0., 0., 0., 1.], [0., 0., half, half]])
        flipped = q.copy()
        flipped[1] *= -1
        links = [(4, 0, [1, 0, 0], q), (5, 4, [2, 0, 0], flipped)]
        at = turn.frame(body, links, [0, 5, 4], 0, .5)
        tip = at[1] @ [1, 0, 0, 1]
        np.testing.assert_allclose(tip, [31+2*half, 41+2*half, 5, 1])
        for fraction in (-.01, 1., np.nan):
            with self.assertRaisesRegex(ValueError, "fraction"):
                turn.frame(body, links, [0, 5, 4], 0, fraction)

    def test_separate_the_face_strips_and_refuse_a_broken_seam(self):
        sizes = [4, 5, *([6]*turn.LASHES)]
        quads = []
        first = 0
        for count in sizes:
            quads.extend([i, i+1, i+2, i+2, i+1, i+3] for i in range(first, first+2*count-2, 2))
            first += 2*count
        indices = np.array(quads)
        roots, end = turn.scalp(indices, first, 1)
        self.assertEqual((roots.tolist(), end), ([0], 8))
        with self.assertRaisesRegex(ValueError, "unexpected brows"):
            turn.scalp(indices, first, 2)
        indices[1, 0] = 1
        with self.assertRaisesRegex(ValueError, "broken hair"):
            turn.scalp(indices, first, 1)

    def test_clipping_and_depth_have_separate_counts(self):
        points = np.array([[0., 10, -2.], [1, 10, -1.5], [0, 10, -7], [0, -8, 0.]])
        skin = np.array([[0., 10, 0]])
        normal = np.array([[0., 0., 1.]])
        row = turn.clearance(points, skin, normal, 0.)
        self.assertEqual((row["point"], row["too_deep"], row["lowest_mm"]), (0, 1, -2.))
        self.assertEqual((row["observed"], row["below_neck"], row["beyond"]), (2, 1, 1))
        with self.assertRaisesRegex(ValueError, "no hair near"):
            turn.clearance(points[2:], skin, normal, 0.)

    def test_pinna_crossing_between_clear_stations(self):
        # A thin rim lies 12 mm from either station. The second strip's
        # centre misses it, but a corner of the ribbon cuts the rim.
        def strip(x):
            return [[x+d, 0., z] for z in (-12., 12.) for d in (-.25, .25)]

        points = np.array(strip(0.) + strip(1.15) + strip(4.))
        face = np.array([[[-2., -1., 0.], [2., -1., 0.], [0., 1., 0.]]])
        q = np.array([[0, 1, 2, 2, 1, 3]]) + np.array([[0], [4], [8]])
        report = turn.crossings(points, q, np.array([0, 4, 8]), {"left": face, "right": face + 100.})
        left = report["left"]
        self.assertEqual(left["crossing_strips"], 2)
        self.assertEqual(left["witness"]["strip"], 0)
        self.assertAlmostEqual(left["witness"]["point_mm"][2], 0.)
        self.assertEqual(report["right"]["crossing_pairs"], 0)
        self.assertIsNone(report["right"]["witness"])

    def test_pinna_edge_pierces_inside_ribbon_and_just_touching_is_separate(self):
        points = np.array([[-2., -2., 0.], [2., -2., 0.], [-2., 2., 0.], [2., 2., 0.]])
        face = np.array([[[-1., 0., -1.], [-1., .1, 1.], [-.5, .1, 1.]]])
        q = np.array([[0, 1, 2, 2, 1, 3]])
        report = turn.crossings(points, q, np.array([0]), {"cut": face, "touch": face + [0., 0., 1.]})
        self.assertEqual(report["cut"]["crossing_pairs"], 1)
        self.assertEqual(report["touch"]["crossing_pairs"], 0)
        with self.assertRaisesRegex(ValueError, "missing"):
            turn.crossings(points, q, np.array([0]), {"cut": face[:0]})

    def test_tilted_pinna_separates_touch_from_one_step_through(self):
        p = np.array([-286, -4909, -2992])
        a = np.array([3, 123, -4])
        b = np.array([-47, 8, 148])
        n = np.cross(a, b)
        face = np.array([p, p+8*a, p+8*b]) / 64
        flat = np.array([p+a+b, p+3*a+b, p+a+3*b]) / 64
        touch = np.array([p+a+b, p+2*a+b+n, p+a+2*b+n]) / 64
        cases = np.stack([flat, touch, touch, touch])
        cases[2, 0, 0] = np.nextafter(touch[0, 0], np.inf)
        cases[3, 0, 0] = np.nextafter(touch[0, 0], -np.inf)
        faces = np.broadcast_to(face, cases.shape)
        for order in (faces, faces[:, ::-1]):
            hits, points = pierce(cases, order)
            np.testing.assert_array_equal(hits, [False, False, False, True])
            np.testing.assert_allclose(points[3], touch[0], rtol=1e-15, atol=0.)
            self.assertFalse(pierce(order, cases)[0].any())

    def test_plane_crossing_must_reach_the_closed_face(self):
        face = np.array([[0., 0., 0.], [2., 0., 0.], [0., 2., 0.]])
        edge = np.array([[1., 1., -1.], [1., 1., 1.], [2., 2., 1.]])
        cases = np.stack([edge, edge, edge])
        cases[1, :2, 0] = np.nextafter(1., np.inf)
        cases[2, :2, 0] = np.nextafter(1., -np.inf)
        hits, points = pierce(cases, np.broadcast_to(face, cases.shape))
        np.testing.assert_array_equal(hits, [True, False, True])
        np.testing.assert_array_equal(points[0], [1., 1., 0.])
        with self.assertRaisesRegex(ValueError, "degenerate"):
            pierce(cases, np.zeros_like(cases))

    def test_cluster_needs_the_actual_tie(self):
        starts = np.array([0, 2, 4])
        skin = np.array([[0., 2., 0.]])
        normal = np.array([[0., 0., 1.]])
        points = np.repeat([[0., 2., -.35], [1., 2., -20.], [2., 2., -20.]], 2, axis=0)
        args = points, starts, skin, normal
        tie = np.array([0., 2., -20.])
        tail = np.array([False, True, True])
        self.assertTrue(turn.roots_at_rest(*args, tie, tail)["passed"])
        self.assertFalse(turn.roots_at_rest(*args, tie, tail[::-1])["passed"])
        self.assertFalse(turn.roots_at_rest(*args)["passed"])
        self.assertFalse(turn.roots_at_rest(*args, np.array([0., 2., -40.]), tail)["passed"])
        # A distant point on the tangent plane is no evidence of attachment.
        points[2:] = [50., 2., 0.]
        self.assertFalse(turn.roots_at_rest(*args)["passed"])

    def test_band_follows_the_tail_and_cannot_swallow_a_scalp_root(self):
        first = np.array([0, 20, 60, 100, 174])
        joints = np.zeros((184, 4), np.uint8)
        joints[[27, 68], 1] = 107
        np.testing.assert_array_equal(turn.tail_starts(first, 184, joints, 107),
                                      [False, True, True, True, False])
        joints[68, 1] = 0
        with self.assertRaisesRegex(ValueError, "misplaced band"):
            turn.tail_starts(first, 184, joints, 107)

    def test_ribbon_turns_count_faces_within_each_strip(self):
        # Each pair of triangles lies in a plane. Reverse both widths
        # on the second strip. The two strips must be independent.
        a = np.array([[-1., 0., 0.], [1., 0., 0.]])
        b = a + [0., 2., 0.]
        good = np.vstack([a, b, a[::-1], b[::-1]])
        first = np.array([0, 4])
        before = turn.ribbon_turns(good, first)["rooted"]
        self.assertEqual((before["segments"], before["opposing_faces"]), (2, 0))
        self.assertEqual(before["reversed_widths"], 0)
        self.assertIsNone(before["first_bad_pair"])
        good[6:] = b
        bad = turn.ribbon_turns(good, first)["rooted"]
        self.assertEqual((bad["opposing_faces"], bad["reversed_widths"]), (1, 1))
        self.assertEqual(bad["first_bad_pair"], dict(strip=1, segment=0))

    def test_single_set_with_integer_joints_and_normalized_weights(self):
        attr = {"POSITION": 0, "JOINTS_0": 2, "WEIGHTS_0": 1}
        formats = [{}, {"normalized": True}, {}]
        turn.check_weight_format(attr, formats)
        turn.check_weight_format(attr, [{}, formats[1], {"normalized": False}])
        for joints, weights in ((True, True), (False, False), (False, 1), (0, True), (None, True)):
            with self.subTest(joints=joints, weights=weights), self.assertRaisesRegex(ValueError, "normalized"):
                turn.check_weight_format(attr, [{}, {"normalized": weights}, {"normalized": joints}])
        with self.assertRaisesRegex(ValueError, "normalized"):
            turn.check_weight_format(attr, [{}, {}, {}])
        for missing in ("JOINTS_0", "WEIGHTS_0"):
            with self.subTest(missing=missing), self.assertRaisesRegex(ValueError, "one set"):
                turn.check_weight_format({k: v for k, v in attr.items() if k != missing}, formats)
        for extra in ({"JOINTS_1": 2}, {"WEIGHTS_1": 1}, {"JOINTS_1": 2, "WEIGHTS_1": 1}):
            with self.subTest(extra=extra), self.assertRaisesRegex(ValueError, "one set"):
                turn.check_weight_format({**attr, **extra}, formats)

    def test_shared_motion_depends_on_total_weight_per_joint(self):
        joints = np.array([[2, 3, 2, 0], [3, 2, 0, 0], [2, 3, 0, 0], [2, 3, 0, 0]], np.uint8)
        raw = np.array([[40000, 5535, 20000, 0], [5535, 60000, 0, 0],
                        [60000, 5535, 0, 0], [60000, 5535, 0, 0]], np.uint16)
        self.assertEqual(turn.paired_binding(joints, raw), dict(rows=2, split_rows=0, first_split_row=None))
        raw[3, :2] = [60001, 5534]
        self.assertEqual(turn.paired_binding(joints, raw), dict(rows=2, split_rows=1, first_split_row=1))
        joints[1, 1] = 255
        self.assertEqual(turn.paired_binding(joints, raw), dict(rows=2, split_rows=2, first_split_row=0))

    def test_right_angle_across_a_strip_with_matching_face_normals(self):
        points = np.array([[0., 0., 0.], [2., 0., 0.], [0., 1., 0.], [0., 2., 0.]])
        info = turn.ribbon_turns(points, np.array([0]))["rooted"]
        self.assertEqual((info["reversed_widths"], info["opposing_faces"], info["degenerate"]), (1, 0, 0))
        self.assertEqual(info["first_bad_pair"], dict(strip=0, segment=0))

    def test_ribbon_turns_distinguish_a_fold_from_a_flat_triangle(self):
        # The two width directions agree. The fourth vertex is on the
        # wrong side of the diagonal. The band has a collapsed face.
        points = np.array([[0., 0., 0.], [2., 0., 0.], [0., 1., 0.], [2., 1., 0.]])
        turn_back = points.copy()
        turn_back[3] = [1., 0., 0.]
        edge = points.copy()
        edge[3] = [1., 0.5, 0.]
        values = np.vstack([points, turn_back, edge])
        report = turn.ribbon_turns(values, np.array([0, 4, 8]), np.array([False, True, True]))
        self.assertEqual(report["rooted"]["opposing_faces"], 0)
        self.assertEqual((report["tail"]["opposing_faces"], report["tail"]["reversed_widths"]), (1, 0))
        self.assertEqual((report["band"]["opposing_faces"], report["band"]["degenerate"]), (0, 1))
        self.assertEqual(report["band"]["first_bad_pair"], dict(strip=2, segment=0))
        with self.assertRaisesRegex(ValueError, "invalid ribbon rows"):
            turn.ribbon_turns(values, np.array([0, 4, 7]))
        values[6, 0] = np.nan
        with self.assertRaisesRegex(ValueError, "invalid ribbon rows"):
            turn.ribbon_turns(values, np.array([0, 4, 8]))

    def test_taper_with_rounding_and_separate_roots(self):
        # Near one metre each tick is one float32 step. A difference of
        # one tick can be rounding. Three consecutive increases cannot.
        def widths(ticks):
            pair = np.zeros((len(ticks), 2, 3))
            pair[:, :, 0] = 1.
            pair[:, 1, 0] += np.array(ticks) * np.spacing(np.float32(1.))
            return turn.ribbon_taper(pair.reshape(-1, 3), np.array([0, 8]))

        good = widths([1024, 1023, 1024, 1018, 4096, 4096])
        self.assertEqual((good["strips"], good["steps"], good["overlapping_steps"]), (2, 4, 3))
        self.assertEqual(good["inverted_strips"], 0)
        self.assertIsNone(good["first_inverted"])
        bad = widths([1024, 1025, 1026, 1027, 4096, 2048])
        self.assertEqual(bad["overlapping_steps"], 3)
        self.assertEqual((bad["inverted_strips"], bad["first_inverted"]), (1, 0))
        self.assertGreater(bad["max_increase_lower_bound_mm"], 0.)
        self.assertEqual(widths([1024, 980, 950, 920, 2048, 2060])["first_inverted"], 1)
        with self.assertRaisesRegex(ValueError, "collapsed ribbon row"):
            widths([1024, 980, 950, 920, 2048, 0])

    def test_strand_steps_exclude_the_next_root_and_the_band(self):
        # Two tied lengths between a rooted strip and the band, then
        # a fine rooted strip. The band extends well below the tips.
        heights = [0, 32, 10, 200, 190, 180, 310, 300, 182, -100, -200, -100, 10, 43]
        centre = np.zeros((len(heights), 3))
        centre[:, 1] = heights
        pair = np.repeat(centre, 2, axis=0)
        pair[::2, 1] -= 0.4
        pair[1::2, 1] += 0.4
        first = 2 * np.array([0, 3, 6, 9, 12])
        tied = np.array([False, True, True, True, False])
        tie = np.array([0., 10., 0.])
        tail = turn.strand_profile(pair, first, tied, tie)
        self.assertEqual(tail["rooted"], dict(strips=2, segments=3, max_step_mm=33.,
                                              longest_strip=4, over_32_mm=1))
        self.assertEqual(tail["band_strip"], 3)
        self.assertEqual(tail["tail"], dict(strips=2, segments=4, max_step_mm=118.,
                                            longest_strip=2, over_32_mm=1, tip_range_mm=2.,
                                            within_lowest_1_mm=1))
        pair[16:18, 1] -= 1.
        changed = turn.strand_profile(pair, first, tied, tie)
        self.assertEqual(changed["tail"]["within_lowest_1_mm"], 2)
        self.assertEqual(turn.strand_profile(pair, first, None)["rooted"]["segments"], 9)
        pair[0, 1] = np.nan
        with self.assertRaisesRegex(ValueError, "invalid strand steps"):
            turn.strand_profile(pair, first, tied)

    def test_pulled_tips_end_at_the_hinge_or_form_wisps(self):
        # Two pulled strips, one loose strip, band, then an edge hair.
        centres = np.zeros((10, 3))
        centres[:, 1] = [102., 12., 50., -13., 0., 60., 0., 80., 0., 90.]
        points = np.repeat(centres, 2, axis=0)
        first = np.arange(0, 20, 4)
        tail = np.array([False, False, True, True, False])
        info = turn.strand_profile(points, first, tail, np.zeros(3))
        self.assertEqual(info["pulled"], dict(strips=2, outside_12_mm=1, furthest_strip=1,
                                               furthest_from_tie_mm=13.))
        moved = turn.strand_profile(points, first, tail, np.array([0., -1., 0.]))
        self.assertEqual(moved["pulled"]["furthest_strip"], 0)
        with self.assertRaisesRegex(ValueError, "missing pulled hair or tie"):
            turn.strand_profile(points, first, tail)

    def test_tail_station_count_must_agree_with_the_groom_revision(self):
        revised = {"groom": "frankenpeople.groom/2"}
        for rows, extras, wrong in [(20, {}, revised), (57, revised, {})]:
            first = np.cumsum([0, 20, 2*rows, 2*rows, 74])
            stop = first[-1] + 10
            joints = np.zeros((stop, 4), np.uint8)
            joints[first[1:3] + 7, 1] = 107
            args = first, stop, joints, 107
            np.testing.assert_array_equal(turn.tail_starts(*args, extras=extras),
                                          [False, True, True, True, False])
            with self.assertRaisesRegex(ValueError, "misplaced band"):
                turn.tail_starts(*args, extras=wrong)
            with self.assertRaisesRegex(ValueError, "unknown tail groom"):
                turn.tail_starts(*args, extras={"groom": "frankenpeople.groom/99"})
            shifted = first.copy()
            shifted[2] += 2
            with self.assertRaisesRegex(ValueError, "misplaced band"):
                turn.tail_starts(shifted, stop, joints, 107, extras=extras)


def damage(file):
    blob = file.read_bytes()
    before = sha256(blob).hexdigest()
    m = turn.Export(file, shared_meshes=("face", "pinna_L", "pinna_R"), blob=blob)
    hair, = [v for v in m.doc["meshes"] if v["name"] == "hair"]
    draw, = hair["primitives"]
    skin = m.doc["skins"][1]
    loose = skin["joints"][len(m.joints):]
    assert loose and turn.inspect(file, blob)["passed"], "use a passing loose-hair head turn"

    def view(data, index):
        accessor = m.doc["accessors"][index]
        buffer = m.doc["bufferViews"][accessor["bufferView"]]
        offset = m.start + buffer.get("byteOffset", 0) + accessor.get("byteOffset", 0)
        dtype = {5121: "u1", 5123: "<u2", 5125: "<u4", 5126: "<f4"}[accessor["componentType"]]
        shape = m.read(index).shape
        return np.frombuffer(data, dtype, int(np.prod(shape)), offset).reshape(shape)

    def check(label, data, reason):
        try:
            out = turn.inspect(file, bytes(data))
        except ValueError as err:
            assert isinstance(reason, str) and reason in str(err), (label, err)
        else:
            assert not out["passed"] and callable(reason) and reason(out), label
        print(json.dumps(dict(file=file.name, sha256=before, damage=label, rejected=True)), flush=True)

    attr = draw["attributes"]
    data = bytearray(blob)
    view(data, draw["indices"])[0, 0] = 1
    check("broken ribbon", data, "broken hair")
    data = bytearray(blob)
    view(data, attr["WEIGHTS_0"])[:2] = 0
    view(data, attr["JOINTS_0"])[:2] = 0
    check("unweighted root", data, "invalid hair weights")
    # Keep each total at 65535 and both edges alike. Only the unused
    # slot is wrong, as when a small share rounds to zero on export.
    data = bytearray(blob)
    weights = view(data, attr["WEIGHTS_0"])
    slot = weights[0].argmin()
    assert not weights[:2, slot].any()
    view(data, attr["JOINTS_0"])[:2, slot] = len(m.joints)
    check("unused hair joint", data, "nonzero hair joint in an unused slot")
    data = bytearray(blob)
    joints = view(data, attr["JOINTS_0"])
    slot = view(data, attr["WEIGHTS_0"])[0].argmax()
    head, neck = (next(i for i in m.joints if m.nodes[i]["name"] == name) for name in ("head", "neck03"))
    joints[0, slot] = neck if joints[0, slot] == head else head
    check("split binding", data, lambda out: out["rest"]["binding"]["first_split_row"] == 0)
    data = bytearray(blob)
    pos = view(data, attr["POSITION"])
    pos[2:4] = pos[2:4][::-1].copy()
    check("folded strip", data, lambda out: out["rest"]["turns"]["rooted"]["opposing_faces"] > 0)
    data = bytearray(blob)
    view(data, skin["inverseBindMatrices"])[len(m.joints), 12] += .02
    check("displaced hinge", data, "detached hair link")
    data = bytearray(blob)
    pos = view(data, attr["POSITION"])
    middle = pos[2:4].mean(axis=0)
    half = pos[1] - pos[0]
    pos[2:4] = [middle - half, middle + half]
    check("inverted taper", data, lambda out: out["rest"]["taper"]["first_inverted"] == 0)
    data = bytearray(blob)
    view(data, attr["POSITION"])[:2, 1] += 1.
    check("root away from scalp and tie", data, lambda out: not out["attachment"]["passed"])
    if m.doc["asset"]["extras"]["hair"] == "ponytail":
        data = bytearray(blob)
        pos = view(data, attr["POSITION"])
        first, stop = turn.scalp(m.read(draw["indices"]), len(pos), draw["extras"]["brows"])
        tail = turn.tail_starts(first, stop, m.read(attr["JOINTS_0"]), len(m.joints), extras=draw["extras"])
        start = first[tail][0]
        pos[:2] = pos[start:start+2]
        check("scalp root hidden in tail", data, lambda out: out["attachment"]["misplaced_starts"] == 1)
    data = bytearray(blob)
    crown = m.vertices[:, 1].argmax()
    view(data, attr["POSITION"])[5] = m.vertices[crown] - .002*m.normals[crown]
    check("vertex inside crown", data, lambda out: out["rows"][0]["too_deep"] and out["rows"][0]["point"] == 5)
    # Cross a real pinna through its widest triangle, away from either
    # station and without detaching the root. Points here are glTF metres.
    data = bytearray(blob)
    pinna = m.vertices[turn.ear_indices(m)["pinna_L"]]
    normals = np.cross(pinna[:, 1]-pinna[:, 0], pinna[:, 2]-pinna[:, 0])
    index = turn.length(normals).argmax()
    normal = normals[index] / turn.length(normals[index])
    triangle = pinna[index]
    along = triangle[1]-triangle[0]
    edge = .0001 * along / turn.length(along)
    middle = triangle.mean(0)
    pos = view(data, attr["POSITION"])
    pos[2:4] = middle + .005*normal + [-edge, edge]
    pos[4:6] = middle - .005*normal + [-edge, edge]
    check("strip through pinna", data, lambda out: out["rest"]["pinnae"]["pinna_L"]["crossing_pairs"] > 0)
    data = bytearray(blob)
    clip, = m.doc["animations"]
    for channel in clip["channels"]:
        if channel["target"]["node"] in loose:
            view(data, clip["samplers"][channel["sampler"]]["output"])[:] = [0, 0, 0, 1]
    check("hair rigid throughout turn", data, lambda out: out["swing_mm"] < out["required_over_mm"])
    assert sha256(file.read_bytes()).hexdigest() == before


if __name__ == "__main__":
    if not __debug__:
        raise SystemExit("enable assertions for the damage tests")
    if len(sys.argv) > 1 and sys.argv[1].endswith(".glb"):
        for path in sys.argv[1:]:
            damage(Path(path))
    else:
        unittest.main()
