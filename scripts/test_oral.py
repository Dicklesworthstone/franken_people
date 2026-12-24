"""Negative controls for the stress study. No renderer or imported model."""
import copy
import json
from pathlib import Path
import tempfile
import unittest
from unittest.mock import patch

import check_face as face
from study_command import digest
from study_oral import check_publication, inspect_arch, plan


class StressPlan(unittest.TestCase):
    def test_upper_lip_compression_is_a_bilateral_closed_jaw_control(self):
        single = {"lips_part", "lip_press", "pucker", "funnel", "chin_raise", "lip_seal"}
        actions = [dict(name=side + name) for name in face.ACTS
                   for side in (("",) if name in single else ("left.", "right."))]
        with patch.object(face, "ACTIONS", []):
            cases, clip = plan({"data": {"face": actions}})
        self.assertEqual(cases[41][0], "pucker 0.5 + chin_raise 0.5")
        for i, (lip, chin) in enumerate(((1, 1), (1, .5), (.5, 1), (.5, .5)), 42):
            key = clip["keys"][i]
            self.assertEqual(key["time_s"], i)
            self.assertEqual(key["pose"]["angles_deg"]["jaw"], 0)
            self.assertEqual(key["pose"]["expression"], {
                "left.upper_lip_raise": lip, "right.upper_lip_raise": lip, "chin_raise": chin})
        self.assertEqual(cases[46][0], "corner_pull + chin_raise")
        self.assertEqual(clip["keys"][47]["pose"]["expression"], {
            "left.brow_lower": 1, "right.brow_lower": 1,
            "left.lid_close": 1, "right.lid_close": 1})


class ArchInventory(unittest.TestCase):
    def test_current_and_original_arch_are_complete(self):
        for last in (3, 4):
            expected = [f"{arch}_{n}_{s}" for arch in ("upper", "lower")
                        for n in range(1, last+1) for s in "LR"]
            self.assertEqual(face.crowns(["face", *reversed(expected)]), expected)
            for bad in (expected[:-1], expected+[expected[0]], expected[:-1]+[expected[0]],
                        expected[:-1]+["upper_9_X"]):
                with self.subTest(last=last, unexpected=bad[-1]), self.assertRaises(face.Fault):
                    face.crowns(bad)


class ArchReceipt(unittest.TestCase):
    def setUp(self):
        root = tempfile.TemporaryDirectory()
        self.addCleanup(root.cleanup)
        self.model = Path(root.name)/"test.glb"
        self.model.write_bytes(b"synthetic receipt control")
        self.names = ("rest", "pucker")
        self.rows = [dict(sample=i, time_s=float(i), skin_triangles=1, skin_pairs=0,
                          first_pairs=[], intersections={},
                          lining={f"{a}_{n}_{s}": dict(crown_vertex=3, skin_triangle=2,
                                                       distance_m=.001*(2-i))
                                  for a in ("upper", "lower") for n in range(1, 5) for s in "LR"})
                     for i in range(len(self.names))]
        self.data = dict(file=self.model.name, sha256=digest(self.model), crowns=16,
                         samples=self.rows, passed=True)

    def check(self, data):
        return inspect_arch("banner\n"+json.dumps(data)+"\nend", self.model, self.names, 16)

    def test_cli_receipt_must_match_the_actual_export(self):
        extras = dict(id="woman", hair="none", portrait="pack", appearance={}, playback={})
        file = dict(published=True, path=str(self.model), bytes=self.model.stat().st_size,
                    sha256=digest(self.model))
        output = dict(artifact=file, motion=dict(samples=2, duration_s=1.),
                      person=dict(id="woman", request=dict(sex="female")),
                      detail="head_and_neck", portrait_sha256="pack", appearance={}, playback={})
        check_publication(self.model, output, extras, "woman", 2)
        for change in (dict(published=False), dict(bytes=0), dict(sha256="0"*64)):
            with self.subTest(change=change), self.assertRaisesRegex(ValueError, "published file"):
                check_publication(self.model, output | {"artifact": file | change}, extras, "woman", 2)
        for change in (dict(id="other"), dict(portrait="replaced"), dict(playback={"new": True})):
            with self.subTest(change=change), self.assertRaisesRegex(ValueError, "head or playback"):
                check_publication(self.model, output, extras | change, "woman", 2)
        with self.assertRaisesRegex(ValueError, "malformed"):
            inspect_arch('{"file":', self.model, self.names, 16)

    def test_tracks_the_closest_pose_for_every_tooth(self):
        row = self.check(self.data)
        self.assertFalse(row["failures"])
        self.assertEqual(len(row["nearest_vertices"]), 16)
        for hit in row["nearest_vertices"].values():
            self.assertEqual((hit["key"], hit["distance_m"]), ("pucker", .001))

    def test_missing_or_changed_clip_and_arch(self):
        for change in (dict(samples=self.rows[:1]), dict(sha256="0"*64),
                       dict(crowns=12), dict(file="other.glb")):
            with self.subTest(fields=list(change)), self.assertRaises(ValueError):
                self.check(self.data | change)
        self.rows[1]["lining"].pop("upper_4_R")
        with self.assertRaisesRegex(ValueError, "missing lining"):
            self.check(self.data)

    def test_stale_sample_or_invalid_distance(self):
        for i in (0, 2):
            broken = copy.deepcopy(self.data)
            broken["samples"][1]["sample"] = i
            with self.assertRaisesRegex(ValueError, "wrong sample"):
                self.check(broken)
        for bad in (None, -1., float("nan"), float("inf")):
            self.rows[0]["lining"]["lower_4_L"]["distance_m"] = bad
            with self.assertRaises((TypeError, ValueError)):
                self.check(self.data)

    def test_hidden_fold_and_posterior_tooth_cannot_pass(self):
        self.rows[0].update(skin_pairs=1, first_pairs=[[7, 13]])
        self.rows[1]["intersections"] = {"lower_4_R face": 18}
        with self.assertRaisesRegex(ValueError, "verdict"):
            self.check(self.data)
        bad = self.check(self.data | {"passed": False})["failures"]
        self.assertEqual([r["key"] for r in bad], list(self.names))
        self.assertEqual(bad[0]["first"], [[7, 13]])
        self.assertEqual(bad[1]["intersections"]["lower_4_R face"], 18)


if __name__ == "__main__":
    unittest.main()
