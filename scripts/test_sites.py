"""Controls for the independent material-site reader.

python3 -B -m unittest discover -s scripts -p test_sites.py
"""
from copy import deepcopy
from hashlib import sha256
import json
from types import SimpleNamespace
import unittest

import numpy as np

from check_sites import (FRAME, check_transfers, check_values, differences, evaluate,
                         reported, validate_index, validate_source, xyz)
from study_sites import HAND_17, HERE, addresses, locate


REST = np.array([[0., 0., 0.], [1., 0., 0.], [0., 1., 0.]])
WEIGHTS = [0.5, 0.25, 0.25]
TIMES = np.array([0., 0.25, 1.])


class PatchTests(unittest.TestCase):
    def setUp(self):
        self.vertices = np.arange(5*39, dtype=np.uint8).reshape(5, 39)
        self.faces = np.array([[1, 0, 3], [4, 2, 1]])
        a, b = [sha256(t).hexdigest() for t in self.vertices[self.faces]]
        self.patches = {"tip": b, "heel": a}

    def test_reordered_faces_keep_all_original_corner_records(self):
        indices = locate(self.vertices, self.faces, self.patches)
        self.assertEqual(list(indices.items()), [("tip", 1), ("heel", 0)])
        self.assertEqual(locate(self.vertices, self.faces[::-1], self.patches), {"tip": 0, "heel": 1})

    def test_new_hand_must_be_complete_and_unique(self):
        revised = self.vertices.copy()
        revised[[0, 4], 0] ^= 1
        a, b = [sha256(t).hexdigest() for t in revised[self.faces]]
        other = {"tip": b, "heel": a}
        expected = {"tip": 1, "heel": 0}
        for v in (revised, self.vertices):
            self.assertEqual(locate(v, self.faces, self.patches, other), expected)
        mixed = self.vertices.copy()
        mixed[4] = revised[4]
        with self.assertRaisesRegex(ValueError, "mixed"):
            locate(mixed, self.faces, self.patches, other)
        with self.assertRaisesRegex(ValueError, "ambiguous"):
            locate(np.vstack((self.vertices, revised)),
                   np.vstack((self.faces, self.faces+len(self.vertices))), self.patches, other)
        with self.assertRaisesRegex(ValueError, "duplicate"):
            locate(self.vertices, self.faces, self.patches, self.patches)

    def test_packed_hand_uses_the_same_ordered_corners_within_each_digit(self):
        path = HERE.parent / "assets" / "body.fpsolid"
        _, ids, signatures = addresses(path)
        raw = path.read_bytes()
        start = 12 + int.from_bytes(raw[8:12], "little")
        header = json.loads(raw[12:start])
        faces = np.frombuffer(raw, dtype="<u4", count=header["faces"]*3,
                              offset=start+39*header["vertices"]).reshape(-1, 3)
        for name, digit, corners in (("tip", "digit1", [238, 286, 285]),
                                      ("pad", "digit1", [942, 943, 991]),
                                      ("thumb", "digit0", [253, 254, 302])):
            first, end = header["regions"][digit][0]
            self.assertLess(first+max(corners), end)
            self.assertEqual(faces[ids[name]].tolist(), [first+i for i in corners])
            self.assertEqual(signatures[name], HAND_17[name])

    def test_reversal_new_weight_and_duplicate_patch_are_rejected(self):
        with self.assertRaisesRegex(ValueError, "missing"):
            locate(self.vertices, self.faces[:, ::-1], self.patches)
        with self.assertRaisesRegex(ValueError, "ambiguous"):
            locate(self.vertices, self.faces[[1, 0, 1]], self.patches)
        self.vertices[0, -1] ^= 1
        with self.assertRaisesRegex(ValueError, "missing"):
            locate(self.vertices, self.faces, self.patches)


class Kinematics(unittest.TestCase):
    def test_uneven_motion(self):
        # Exact interior derivative for a quadratic translation.
        frames = REST + (TIMES**2)[:, None, None]*[0., 0., 1.]
        a = evaluate(REST, frames, WEIGHTS, TIMES)
        np.testing.assert_allclose(a["point"][:, 2], TIMES**2)
        np.testing.assert_allclose(a["speed"][:, 2], [0.25, 0.5, 1.25])
        np.testing.assert_allclose(a["stretch"], 1.)
        np.testing.assert_allclose(a["turn"], 0.)
        check_values(differences(a, a), "reference")

    def test_spin_and_stretch(self):
        steps = np.array([-0.01, 0., 0.01])
        frames = np.stack([REST @ np.array([[np.cos(t), 0., -np.sin(t)],
                                            [0., 1., 0.],
                                            [np.sin(t), 0., np.cos(t)]])
                           for t in steps])
        moving = evaluate(REST, frames, WEIGHTS, steps+0.01)
        np.testing.assert_allclose(moving["turn"][1], [0., np.sin(0.01)/0.01, 0.])
        # An axial vector changes sign under reflection of the other axis.
        mirrored = evaluate(REST, frames*[-1, 1, 1], WEIGHTS, steps+0.01)
        np.testing.assert_allclose(mirrored["turn"][1], -moving["turn"][1])
        self.assertEqual(mirrored["normal"][1, 2], -1.)
        ordered = evaluate(REST, frames[:, [0, 2, 1]], WEIGHTS, steps+0.01)
        np.testing.assert_allclose(ordered["point"], moving["point"])
        with self.assertRaisesRegex(ValueError, "normal_rad"):
            check_values({"normal_rad": differences(ordered, moving)["normal_rad"]}, "winding")
        stretch = evaluate(REST, (REST*[1.5, .75, 1])[None].repeat(3, 0), WEIGHTS, TIMES)
        np.testing.assert_allclose(stretch["stretch"], [[.75, 1.5]]*3)
        np.testing.assert_array_equal(xyz([1, 3, -2]), [1, 2, 3])

    def test_invalid_samples(self):
        frames = np.stack([REST]*3)
        for times in ([0., 0., 1.], [1., 0., 2.], [0., 1., np.inf]):
            with self.assertRaisesRegex(ValueError, "sample times"):
                evaluate(REST, frames, WEIGHTS, times)
        for weights in ([0., 1., 1.], [0., -1., 2.], [np.nan, 0., 1.]):
            with self.assertRaisesRegex(ValueError, "invalid weights"):
                evaluate(REST, frames, weights, TIMES)
        with self.assertRaisesRegex(ValueError, "collapsed bind"):
            evaluate(REST*0., frames, WEIGHTS, TIMES)
        frames[2, 2] = frames[2, 0]
        with self.assertRaisesRegex(ValueError, "degenerate"):
            evaluate(REST, frames, WEIGHTS, TIMES)

    def test_transcript(self):
        rows = [dict(time_s=t, source=dict(point_m=[.25, .25, 0.], vertices_m=REST,
                                           tangents=[[1., 0., 0.], [0., 1., 0.]],
                                           normal=[0., 0., 1.], stretch=[1., 1.],
                                           motion=dict(interval_s=window, material_m_s=[0.]*3,
                                                       angular_rad_s=[0.]*3, vertices_m_s=REST*0.)))
                for t, window in zip(TIMES, ([0., .25], [0., 1.], [.25, 1.]), strict=True)]
        reported(rows, "source")
        for key, bad in (("normal", [0.]*3), ("tangents", [[1., 0., 0.], [0., -1., 0.]])):
            changed = deepcopy(rows)
            changed[1]["source"][key] = bad
            with self.assertRaisesRegex(ValueError, "orientation"):
                reported(changed, "source")
        for key, bad in (("interval_s", [0., .25]), ("vertices_m_s", REST)):
            changed = deepcopy(rows)
            changed[1]["source"]["motion"][key] = bad
            with self.assertRaises(ValueError):
                reported(changed, "source")


class Address(unittest.TestCase):
    def test_source_and_unused_patch(self):
        mesh = SimpleNamespace(vertices=np.vstack((REST, [1., 1., 0.])),
                               faces=np.array([[0, 1, 2], [1, 3, 2]]))
        surface = dict(model="v", basis_sha256="basis", fit_id="fit",
                       topology_sha256="895ada5e6c815810b40ecda9dca3910d3f666737a2154dfc9c33c4664e621941")
        site = dict(schema="frankenpeople.site/1", surface=surface, barycentric=WEIGHTS,
                    primitive=0, triangle=0, vertices=[0, 1, 2],
                    id="site1_97398e9fc11a9b8b466cfc66079128c7833b8b60dedf7a5a0b6cd91fcea7e7e6")
        validate_source(mesh, {"pad": site})
        for key, bad in (("barycentric", [.25, .5, .25]), ("vertices", [0, 2, 1]),
                         ("surface", dict(surface, fit_id="new"))):
            with self.assertRaises(ValueError):
                validate_source(mesh, {"pad": dict(site, **{key: bad})})
        mesh.faces[1] = [1, 2, 3]
        with self.assertRaisesRegex(ValueError, "topology"):
            validate_source(mesh, {"pad": site})

    def test_absent_mapping(self):
        site = dict(region="arm", correspondence="unestablished", side="left",
                    surface=dict(model="v", fit_id="a", basis_sha256="b"))
        extras = dict(model="v", id="a", shapeBasis="b", note="test", playback={})
        address = dict(coverage="unsupported", target="light", reason="No map")
        sample = dict(time_s=0., pose_sha256="f"*64, projected=None, error=None)
        trace = dict(site=deepcopy(site), mapping=address, samples=[sample],
                     coordinate_frame=FRAME, playback={}, note="test")
        report = dict(schema="frankenpeople.sites/1", target="light",
                      coverage=[dict(region="arm", requested=1, mapped=0)],
                      sites=[dict(capture=None, name="a", trace=trace)])
        args = [report, {"a": site}, extras, [0.], "light"]
        self.assertEqual(validate_index(*args), {})
        sample["projected"] = {}
        with self.assertRaisesRegex(ValueError, "measurement"):
            validate_index(*args)
        sample["projected"] = None
        trace["site"]["side"] = "right"
        with self.assertRaisesRegex(ValueError, "address"):
            validate_index(*args)
        trace["site"]["side"] = "left"
        report["coverage"][0]["mapped"] = 1
        with self.assertRaisesRegex(ValueError, "coverage"):
            validate_index(*args)


class Work(unittest.TestCase):
    def test_sliding_over_still_skin(self):
        # Unit x-force applied a quarter metre out along z. The y moment
        # comes entirely from the couple. Only the search point moves.
        offset = dict(local_m=[0., 0., .25], rate_m_s=[0.]*3)
        load = dict(force_n=[1., 0., 0.], origin_m=[0.]*3, offset=offset,
                    query_weight_rates_s_inv=[-1., 1., 0.])
        expected = [dict(sample=0, load=load)]
        site = dict(barycentric=WEIGHTS)
        source = dict(point_m=[.25, .25, 0.], normal=[0., 0., 1.], tangents=REST[1:],
                      vertices_m=REST, motion=dict(vertices_m_s=REST*0., angular_rad_s=[0.]*3))
        row = dict(time_s=0., source=source, pose_sha256="e"*64)
        power = dict(material_m_s=[0.]*3, sliding_m_s=[1., 0., 0.], proxy_m_s=[0.]*3,
                     proxy_w=0., couple_w=0., offset_change_w=0., vertex_w=0., query_only_w=1.)
        transfer = dict(site=site, applied=load, time_s=0., coordinate_frame=FRAME,
                        pose_sha256=row["pose_sha256"], point_m=[.25, .25, .25],
                        vertex_forces_n=[[.5, 0., 0.], [.25, 0., 0.], [.25, 0., 0.]],
                        resultant_n=[1., 0., 0.], couple_nm=[0., .25, 0.],
                        moment_nm=[0., .25, -.25], power=power)
        check_transfers([row], [transfer], site, expected)
        for key, bad in (("couple_nm", [0.]*3), ("moment_nm", [0.]*3),
                         ("time_s", 1.), ("power", dict(power, proxy_w=1.)),
                         ("power", dict(power, query_only_w=0.))):
            with self.assertRaises(ValueError):
                check_transfers([row], [dict(transfer, **{key: bad})], site, expected)


if __name__ == "__main__":
    unittest.main()
