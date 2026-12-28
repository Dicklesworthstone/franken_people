"""Regression controls for GLB split lids, globe dimensions and neutral pupils."""
from contextlib import redirect_stdout
import io
import json
from struct import pack
from types import SimpleNamespace
import unittest

from check_lids import SKIN, adult_size, check, compare, diameter, join_skin, pupil


def window(widths=(24., 24.), *, slope=0., split=True, stripe=False, short=False):
    """Two flat targets behind rectangular openings, with unshared index spaces."""
    binary = bytearray()
    doc = dict(asset=dict(version="2.0", extras=dict(id="target")), buffers=[], meshes=[],
               nodes=[], bufferViews=[], accessors=[])

    def write(rows, kind, fmt):
        start = len(binary)
        for row in rows:
            binary.extend(pack(fmt, *row))
        number = len(doc['accessors'])
        doc['bufferViews'].append(dict(buffer=0, byteOffset=start, byteLength=len(binary)-start))
        doc['accessors'].append(dict(bufferView=number, count=len(rows), type=kind,
                                     componentType=5125 if fmt == "<I" else 5126))
        return number

    def mesh(name, points, triangles, uv=None):
        pos = write([(x/1000, z/1000, -y/1000) for x,y,z in points], "VEC3", "<fff")
        attrs = dict(POSITION=pos)
        if uv:
            attrs["TEXCOORD_0"] = write(uv, "VEC2", "<ff")
        idx = write([(i,) for f in triangles for i in f], "SCALAR", "<I")
        doc["nodes"].append(dict(mesh=len(doc["meshes"])))
        doc["meshes"].append(dict(name=name, primitives=[dict(attributes=attrs, indices=idx)]))

    def slabs(name, panels):
        points, triangles = [], []
        for x, lo, hi, y in panels:
            i = len(points)
            points.extend([(x+u,y,z) for u,z in [(-16,lo),(16,lo),(16,hi),(-16,hi)]])
            triangles.extend([(i,i+1,i+2),(i,i+2,i+3)])
        mesh(name, points, triangles)

    back = []
    for eye, x, width, name in zip("LR", (32., -32.), widths, SKIN[1:], strict=True):
        w = width/2
        points = [(x+u, u*slope, z) for u,z in [(-w,-w),(w,-w),(w,w),(-w,w)]]
        points.extend([(x,0.,0.),(x,5.,0.)])
        mesh("globe_"+eye, points, [(4,i,(i+1)%4) for i in range(4)],
             [(0.,0.),(1.,0.),(1.,1.),(0.,1.),(.5,.5),(.5,.5)])
        back.append((x,-14.,14.,3.))
        panels = [(x,-14.,-3.5,-2.),(x,3.5,14.,-2.)]
        if stripe and eye == "R":
            panels.append((x,-.1,.1,-2.))
        if split:
            slabs(name, panels)
        else:
            back.extend(panels)
    slabs("face", back)
    if short:
        doc["bufferViews"][0]["byteLength"] -= 4
    doc["buffers"].append(dict(byteLength=len(binary)))
    header = json.dumps(doc).encode()
    header += b" " * (-len(header)%4)
    data = (pack("<4sIII4s", b"glTF", 2, 28+len(header)+len(binary), len(header), b"JSON")
            + header + pack("<I4s", len(binary), b"BIN\0") + binary)
    return SimpleNamespace(name="target.glb", read_bytes=lambda: data)


class NeutralLids(unittest.TestCase):
    def test_rays_on_export_layouts_detect_size_tilt_and_divided_aperture(self):
        def report(**options):
            output = io.StringIO()
            with redirect_stdout(output):
                ok = check(window(**options), adult=True)
            row = json.loads(output.getvalue())
            self.assertEqual(row["passed"], ok)
            return row

        split = report()
        self.assertTrue(split["passed"])
        self.assertEqual(split["eyes"], report(split=False)["eyes"])
        for eye in split["eyes"]:
            self.assertEqual(eye["continuous_columns"], 193)
            self.assertAlmostEqual(eye["central_height_mm"], 7., delta=.2)
        for side in ("L", "R"):
            wide = report(widths=[30. if s == side else 24. for s in "LR"])
            self.assertFalse(wide["passed"])
            self.assertFalse(wide["within_adult_band"])
            self.assertAlmostEqual(wide["diameter_mm"][side], 30., places=4)
        stripe = report(stripe=True)
        self.assertFalse(stripe["passed"])
        self.assertFalse(stripe["eyes"][0]["fragmented"])
        self.assertTrue(stripe["eyes"][1]["fragmented"])
        tilted = report(slope=.02)
        self.assertFalse(tilted["passed"])
        self.assertGreater(tilted["eyes"][0]["corneal_tilt_deg"], 1.)
        with self.assertRaisesRegex(ValueError, "buffer view"):
            report(short=True)

    def test_the_two_moving_patches_have_their_own_index_spaces(self):
        parts = {
            name: ([(x, i, z) for x, z in [(0, 0), (1, 0), (0, 1)]], [(0, 1, 2)])
            for i, name in enumerate(SKIN)
        }
        self.assertEqual(join_skin({'face': parts['face']}), parts['face'])
        points, triangles = join_skin(dict(reversed(list(parts.items()))))
        self.assertEqual(triangles, [(0, 1, 2), (3, 4, 5), (6, 7, 8)])
        for i, triangle in enumerate(triangles):
            self.assertEqual([points[k][1] for k in triangle], [i]*3)
        for missing in SKIN:
            with self.assertRaisesRegex(ValueError, "incomplete"):
                join_skin({k:v for k,v in parts.items() if k != missing})

    def test_the_ruler_cannot_shrink_with_the_globe_or_average_out_a_bad_eye(self):
        def width(centre, radius):
            return diameter(([(centre-radius, 0., 0.), (centre+radius, 0., 0.)], []))

        self.assertTrue(adult_size(dict(L=width(32., 12.1), R=width(-32., 12.1))))
        self.assertTrue(adult_size(dict(L=23., R=25.)))
        self.assertFalse(adult_size(dict(L=width(32., 15.), R=width(-32., 15.))))
        for left,right in [(22.9, 25.1), (24., 30.), (30., 24.), (24., 22.99)]:
            self.assertFalse(adult_size(dict(L=left, R=right)))
        self.assertFalse(adult_size(dict(L=24.)))
        for radius in (0., float("nan"), float("inf")):
            with self.assertRaises(ValueError):
                width(32., radius)


class NeutralPole(unittest.TestCase):
    def test_front_is_negative_y_and_cannot_be_chosen_by_vertex_order(self):
        front = (31., -80., 1650.)
        back = (31., -50., 1650.)
        nasal = (29., -81., 1650.)
        for points in [(front, back, nasal), (back, front, nasal)]:
            self.assertEqual(pupil(points, [(.5, .5), (.5, .5), (.45, .5)]), front)
        for points in [(), (front,), (front, front), (front, back, nasal),
                       (front, (31., float("nan"), 0.))]:
            with self.assertRaises(ValueError):
                pupil(points, [(.5, .5)]*len(points))

    def test_each_coordinate_and_side_are_checked(self):
        base = dict(id="one", pupil_mm={"L": [31., -80., 1650.], "R": [-31., -80., 1650.]})
        self.assertTrue(compare(base, base)["passed"])
        with self.assertRaises(ValueError):
            compare(base, dict(base, id="two"))
        for side in "LR":
            for axis in range(3):
                current = {k: p.copy() for k, p in base["pupil_mm"].items()}
                current[side][axis] += 2.72 if axis == 1 else .02
                shift = compare(dict(base, pupil_mm=current), base)
                self.assertFalse(shift["passed"])
                self.assertGreater(shift["shift_mm"][side], shift["limit_mm"])


if __name__ == "__main__":
    unittest.main()
