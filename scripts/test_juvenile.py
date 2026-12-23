"""Challenge subject, table, pose and branch checks using the actual growth exports.

python3 scripts/test_juvenile.py out/growth out/measurements
"""
from copy import copy, deepcopy
from hashlib import sha256
import json
from pathlib import Path
import sys

import numpy as np

from arm_clearance import axis_contacts, clearance, contact_interval, self_contacts
from check_juvenile import (Chart, arm_endpoints, decode, follow_ring, identity, measure,
                            pose_weights, segment_faces, verify_pose)
from check_tapes import area, section as plane_section
from measure_growth import check_bytes, ratios, read


def reject(label, expected, check):
    try:
        check()
    except (AssertionError, ValueError) as error:
        assert expected in str(error), (label, error)
        print(json.dumps(dict(damage=label, rejected=True, reason=str(error))))
        return
    raise AssertionError("accepted " + label)


def check_segment():
    # Include coplanar paths whose boxes overlap but whose geometry does
    # not. A test of just the signed distance to the plane would miss it.
    triangle = np.array([[0., 0., 0.], [1., 0., 0.], [0., 1., 0.]])
    for name, a, b, hit in [
        ("crossing", [.25, .25, -1.], [.25, .25, 1.], True),
        ("miss", [.75, .75, -1.], [.75, .75, 1.], False),
        ("edge", [.5, .5, -1.], [.5, .5, 1.], True),
        ("vertex", [0., 0., 1.], [0., 0., 0.], True),
        ("stops short", [.25, .25, -1.], [.25, .25, -.1], False),
        ("coplanar across", [-1., .25, 0.], [2., .25, 0.], True),
        ("coplanar inside", [.25, .25, 0.], [.375, .25, 0.], True),
        ("coplanar clear", [.5, .75, 0.], [.75, .5, 0.], False),
    ]:
        interval = {"crossing": (.5, .5), "edge": (.5, .5), "vertex": (1., 1.),
                    "coplanar across": (1/3, 7/12), "coplanar inside": (0., 1.)}.get(name)
        for points in (triangle, triangle[::-1]):
            for start, end in ((a, b), (b, a)):
                result = segment_faces(points, np.array([[0, 1, 2]]), np.array(start), np.array(end))
                assert result == ([0] if hit else []), (name, result)
                clipped = contact_interval(points, start, end)
                if hit:
                    expected = interval if start is a else (1-interval[1], 1-interval[0])
                    np.testing.assert_allclose(list(map(float, clipped)), expected, atol=1e-15, rtol=0)
                else:
                    assert clipped is None
        print(json.dumps(dict(segment=name, contact=hit, orientations=4)))
    # A shared edge is two face contacts at one station. Keep both face
    # identities. Even an unlocatable contact remains in the receipt.
    square = np.vstack((triangle, [1., 1., 0.]))
    faces = np.array([[0, 1, 2], [3, 2, 1], [0, 0, 3]])
    start, end = np.array([.5, .5, -.25]), np.array([.5, .5, .75])
    hits = axis_contacts(square, faces, start, end)
    assert hits["length_m"] == 1.
    assert hits["hits"] == [
        dict(face=0, kind="point", from_shoulder_m=[.25, .25]),
        dict(face=1, kind="point", from_shoulder_m=[.25, .25]),
        dict(face=2, kind="unresolved", from_shoulder_m=None)]
    along = axis_contacts(square, faces[:1], [-1., .25, 0.], [2., .25, 0.])
    assert along["hits"] == [dict(face=0, kind="overlap", from_shoulder_m=[1., 1.75])]


def check_surfaces():
    # Test closed contact, an inverted gap with no contact, and projected
    # triangles crossing only at edges. No vertex lies in the other triangle
    # in the last case, so sampling arm vertices alone misses the overlap.
    faces = np.arange(6).reshape(2, 3)
    ids = np.array([0, 1])
    outer = np.array([[1., 0., 0.], [1., 3., 0.], [1., 0., 3.]])
    inner = np.array([[0., .5, .5], [0., 1., .5], [0., .5, 1.]])
    across = np.array([[-2., -2., -.5], [2., 2., -.5], [2., 2., .5]])
    through = np.array([[0., -.5, -2.], [0., -.5, 2.], [0., .5, 2.]])
    for label, arm, wall, minimum, hit in [
        ("arm outside", outer, inner, 1., False),
        ("arm inside", outer, inner+[1.25, 0., 0.], -.25, False),
        ("coplanar overlap", outer, inner+[1., 0., 0.], 0., True),
        ("vertex contact", outer, outer+[0., -3., 0.], 0., True),
        ("edge contact", outer, outer*[1., -1., 1.], 0., True),
        ("crossed edges", across, through, -.5, True),
    ]:
        for sign in (-1, 1):
            pts = np.vstack((arm, wall))*[sign, 1, 1]
            for triangles in (faces, faces[:, ::-1]):
                gap, pairs = clearance(pts, triangles, ids[:1], ids[1:], sign)
                assert gap["gap_m"] == minimum and gap["faces"] == [0, 1], label
                assert pairs.tolist() == ([[0, 1]] if hit else []), label
                assert np.array_equal(self_contacts(pts, triangles, ids), pairs), label
        print(json.dumps(dict(surface=label, gap_m=minimum, contact=hit, orientations=4)))

    # Disjoint projections with overlapping boxes, including a common X.
    separated = np.vstack((outer, inner+[1., 1.5, 1.5]))
    assert not len(self_contacts(separated, faces, ids))
    reject("disjoint arm", "do not overlap",
           lambda: clearance(separated, faces, ids[:1], ids[1:], 1))
    flat = outer[:, [1, 0, 2]]
    reject("edge-on pair", "project edge-on",
           lambda: clearance(np.vstack((flat, flat)), faces, ids[:1], ids[1:], 1))
    # A joint edge is shared topology, not a collision.
    joined = np.array([[0, 1, 2], [1, 0, 3]])
    assert not len(self_contacts(np.vstack((outer, inner)), joined, ids))


def cut_area(points, patch, shoulder, elbow):
    """Sum the oriented triangle cuts in space, without forming a planar polygon.

    This control has one closed contour through its standing arm.
    """
    indices, faces = patch
    normal = (shoulder-elbow) / np.linalg.norm(shoulder-elbow)
    vertices = points[indices] - (shoulder+elbow)/2
    offsets = vertices @ normal
    total = np.zeros(3)
    for i, j, k in faces:
        if (offsets[i] < 0) == (offsets[j] < 0) == (offsets[k] < 0):
            continue
        start = end = None
        for u, v in ((i, j), (j, k), (k, i)):
            a, b = offsets[u], offsets[v]
            if a < 0 <= b:
                start = (b*vertices[u]-a*vertices[v])/(b-a)
            if b < 0 <= a:
                end = (a*vertices[v]-b*vertices[u])/(a-b)
        assert start is not None and end is not None
        total += np.cross(start, end)
    return abs(total @ normal) / 2


def check_ring():
    # A square sleeve widens from 2 to 4 across. Moving the sleeve up
    # changes its midpoint cut while preserving the original material loop.
    corners = [(-1., -1.), (1., -1.), (1., 1.), (-1., 1.)]
    vertices = np.array([(s*x, s*y, z) for s, z in [(1., -1.), (2., 1.)] for x, y in corners])
    faces = [tri for i in range(4) for j in [(i+1) % 4] for tri in [(i, j, 4+j), (i, 4+j, 4+i)]]
    axis = np.array([0., 0., 1.])
    plane = dict(origin_m=[0., 0., 0.], normal=axis)
    (ring, edges), = plane_section(vertices, faces, plane, with_edges=True)
    assert area(ring) == 9. and len(edges) == 8
    edges.reverse()
    raised = vertices + .5*axis
    fresh, = plane_section(raised, faces, plane)
    assert area(fresh) == 6.25
    tracked = follow_ring(raised, edges, axis, -axis)
    assert tracked == dict(signed_projected_area_m2=9., axial_range_m=[.5, .5], length_m=12.)
    # Rotate the rig and the loop together, then flip the loop alone.
    offset = np.array([-3., 25., 4.])
    rotated = np.roll(raised, 1, axis=1) + offset
    other = np.roll(axis, 1)
    assert follow_ring(rotated, edges, offset+other, offset-other) == tracked
    assert follow_ring(raised[::-1], edges, axis, -axis)["signed_projected_area_m2"] == -9.
    reject("collapsed arm axis", "invalid arm ring", lambda: follow_ring(vertices, edges, axis, axis))


def check(models, tables, pack):
    check_segment()
    check_surfaces()
    check_ring()
    refs = read(tables)
    raw = (tables / "67m.csv").read_bytes()
    reject("short table", "aggregate table", lambda: check_bytes("67m", raw[:-1]))
    reject("swapped table", "aggregate table", lambda: check_bytes("67f", raw))
    reject("arm depth as girth", "aggregate table",
           lambda: check_bytes("231f", (tables / "235f.csv").read_bytes()))

    chart = Chart(pack)
    path = models / "girl-5-stand.glb"
    report = json.loads(path.with_suffix(".glb.json").read_bytes())
    blob = path.read_bytes()

    def load(meta=report, data=blob):
        return decode(path, meta, data, chart, 5, "female", "stand")

    valid = load()
    weights = pose_weights(valid)
    ambiguous = copy(valid)
    ambiguous.nodes = deepcopy(valid.nodes)
    next(n for n in ambiguous.nodes if "mesh" in n)["weights"] = [*valid.default, 1.]
    reject("different node weights", "overrides pose weights", lambda: pose_weights(ambiguous))
    animated = copy(valid)
    animated.channels = {(0, "translation"): np.zeros((2, 3))}
    reject("animated weights study", "expected a still pose", lambda: pose_weights(animated))
    # Even when this standing export has no shape targets, exercise the
    # channel mapping that a pose with multiple displacements needs.
    tagged = copy(valid)
    tagged.doc = deepcopy(valid.doc)
    tagged.nodes = tagged.doc["nodes"]
    node, = (n for n in tagged.nodes if "mesh" in n)
    node["weights"] = [0.25, 0.75]
    tagged.default = np.array(node["weights"])
    extras = tagged.doc["meshes"][0].setdefault("extras", {})
    extras["targetNames"] = ["A", "B"]
    assert pose_weights(tagged) == {"A": 0.25, "B": 0.75}
    extras["targetNames"] = ["A", "A"]
    reject("repeated target", "duplicate pose target", lambda: pose_weights(tagged))
    extras["targetNames"] = ["A", []]
    reject("invalid target", "invalid pose target", lambda: pose_weights(tagged))
    extras["targetNames"] = ["A", "B"]
    tagged.default[0] = np.nan
    reject("invalid weight", "non-finite pose weight", lambda: pose_weights(tagged))
    reject("missing reference", "missing reference", lambda: measure(models, chart, 5, "female", None))
    reject("borrowed reference", "unexpected reference",
           lambda: measure(models, chart, 4, "female", refs[5, "female"]))
    reject("survey on adult control", "unexpected reference",
           lambda: measure(models, chart, "lean", "female", refs[5, "female"]))
    tall = deepcopy(report["person"])
    tall["height_m"] = 1.8796
    tall["request"].update(age_years=28, height_m=1.8796, mass_kg=55)
    assert identity("tall", "female", tall) != report["person"]["id"]
    reject("omitted body fat", "wrong controls", lambda: identity("tall-18", "female", tall))
    tall["request"]["height_m"] = np.nextafter(1.8796, 2.)
    reject("changed last decimal", "wrong controls", lambda: identity("tall", "female", tall))
    reject("damaged payload", "changed GLB", lambda: load(data=blob[:-4]))
    for field, key, value, reason in (
        ((), "study", "raised", "incorrect study"),
        (("person", "request"), "age_years", 3, "wrong subject"),
        (("person", "request"), "sex", "male", "wrong subject"),
        (("person", "request"), "mass_kg", 17, "wrong size"),
        (("person", "request", "build"), "arms", 0.5, "wrong controls"),
        (("person",), "height_source", "who_median24_to60_months", "wrong controls"),
        (("person",), "id", "unrelated", "mixed models"),
        (("fit",), "density_assumption_kg_m3", 1000., "wrong density"),
        (("fit",), "mass_proxy_kg", 19., "wrong fitted mass"),
        (("fit",), "height_m", 1.11, "wrong fitted height"),
        (("fit",), "basis_sha256", "0" * 64, "different basis"),
    ):
        bad = deepcopy(report)
        target = bad
        for name in field:
            target = target[name]
        target[key] = value
        reject(key, reason, lambda: load(bad))

    # Attack both sides of the identity comparison together, preserving the
    # buffer layout, height, sex, request and GLB integrity check.
    forged = deepcopy(report)
    known = forged["person"]["id"].encode("ascii")
    alternate = b"fp1_" + b"0"*64
    assert known in blob and known != alternate
    renamed = blob.replace(known, alternate)
    forged["person"]["id"] = alternate.decode("ascii")
    forged["sha256"] = sha256(renamed).hexdigest()
    reject("relabelled request", "mixed models", lambda: load(forged, renamed))

    # Replacing the GLB and its checksum together must still fail on pose.
    raised = (models / "girl-5-raised.glb").read_bytes()
    renamed = dict(report, sha256=sha256(raised).hexdigest())
    reject("renamed pose", "wrong arm elevation", lambda: load(renamed, raised))
    caliper = models / "girl-5-calipers.glb"
    controls = decode(caliper, json.loads(caliper.with_suffix(".glb.json").read_bytes()),
                      caliper.read_bytes(), chart, 5, "female", "calipers")
    wrist = next(i for i, node in enumerate(controls.nodes) if node["name"] == "wrist.R")
    elbow = next(i for i, node in enumerate(controls.nodes) if node["name"] == "lowerarm01.R")
    palette = controls.transforms(0, 0.)
    # Only mutate this decoded pose. Keep the upper arm down and direct
    # the forearm backwards, without changing its length.
    palette[wrist, :3, 3] = 2 * palette[elbow, :3, 3] - palette[wrist, :3, 3]
    reject("reversed forearm", "forearm not forward",
           lambda: verify_pose(controls.nodes, palette, "calipers"))

    points, joints = valid.skin(0, 0.)
    bad_axis = joints.copy()
    shoulder = next(i for i, node in enumerate(valid.nodes) if node["name"] == "upperarm01.R")
    bad_axis[shoulder] = joints[elbow]
    reject("zero arm span", "invalid right upper arm axis",
           lambda: chart.arm(points, valid.nodes, bad_axis))
    for side in ("right", "left"):
        other = points.copy()
        other[chart.arms[side][0], 0] *= -1.
        reject(f"reflected {side} arm", f"missing or ambiguous {side} upper arm section",
               lambda: chart.arm(other, valid.nodes, joints, side))
    # Drive one triangle through the proximal shaft, clear of the tape
    # halfway down. The midpoint test alone must still pass unchanged.
    p, q = joints[shoulder], joints[elbow]
    assert not segment_faces(points, chart.faces, p, q)
    # Reversing a line with an endpoint on the mesh used to make the
    # contact disappear. Sample the real skin at a fixed face stride.
    for face in chart.faces[::3200]:
        tip = points[face[0]]
        for start, end in ((p, tip), (tip, p)):
            assert segment_faces(points, face[None, :], start, end) == [0]
    before = chart.arm(points, valid.nodes, joints)
    direct = cut_area(points, chart.arms["right"], p, q)
    assert abs(before["arm_area_m2"]-direct) < 1.e-12
    centre = p + .32*(q-p)
    vertices = chart.arms["right"][0]
    nearest = vertices[np.argmin(np.linalg.norm(points[vertices]-centre, axis=1))]
    index = np.flatnonzero((chart.faces == nearest).any(axis=1))[0]
    face = chart.faces[index]
    damaged = points.copy()
    damaged[face] += centre - points[face].mean(axis=0)
    assert chart.arm(damaged, valid.nodes, joints) == before
    hits = segment_faces(damaged, chart.faces, p, q)
    assert index in hits
    locations = axis_contacts(damaged, chart.faces, p, q)
    contact = locations["hits"][hits.index(index)]
    assert contact["kind"] == "point" and contact["face"] == index
    assert abs(contact["from_shoulder_m"][0]/locations["length_m"] - .32) < 1e-10
    print(json.dumps(dict(damage="crossing above mid-arm", rejected=True, faces=hits)))
    collapsed = points.copy()
    a, b, _ = chart.faces[0]
    collapsed[b] = points[a]
    reject("collapsed triangle", "bad triangle", lambda: chart.angles(collapsed))
    for window, mask in chart.windows.items():
        for side in (-1, 1):
            index = np.flatnonzero(mask & (side * chart.midpoint_mm[:, 0] > 0))[0]
            i, j = chart.adjacent[index]
            a, b = chart.edge[index]
            c, = set(chart.faces[i]) - {a, b}
            d, = set(chart.faces[j]) - {a, b}
            folded = points.copy()
            folded[c] = 0.8 * points[d] + 0.1 * (points[a] + points[b])
            result = chart.angles(folded)
            assert result[window]["over_60"] > 0 and result[window]["max_deg"] > 179.
            print(json.dumps(dict(damage=window, side=side, rejected=True)))
    row = measure(models, chart, 5, "female", refs[5, "female"])
    assert row["pass_angles"] and row["pass_arm_axes"]
    assert row["pass_surface_windows"]
    assert set(row["surface_windows"]) == {"bind", "stand", "raised", "calipers"}
    for pose, detail in row["surface_windows"].items():
        sides = {"left", "right"} if pose in ("stand", "calipers") else set()
        assert set(detail["windows"]) == {"axilla", "pelvis"} | sides
        assert detail["clear"] and detail["contact_pairs"] == 0
        assert all(not r["count"] and not r["examples"] for r in detail["windows"].values())
        assert set(detail["lateral"]) == sides
        for gap in detail["lateral"].values():
            assert gap["gap_m"] > 0. and gap["projected_pairs"] > 0
            assert len(gap["faces"]) == 2
    assert set(row["arm_axis_faces"]) == {"bind", "stand", "raised", "calipers"}
    assert all(pair == {"left": [], "right": []} for pair in row["arm_axis_faces"].values())
    for pair in row["arm_axis_contacts"].values():
        assert all(detail["length_m"] > 0 and not detail["hits"] for detail in pair.values())
    assert set(row["arm_axis_clearance_m"]) == {"bind", "stand", "raised", "calipers"}
    for pair in row["arm_axis_clearance_m"].values():
        assert set(pair) == {"left", "right"} and min(pair.values()) > 0.
    tapes = row["upper_arm_tape_m"]
    assert set(tapes) == {"bind", "stand", "raised", "calipers"}
    for pair in tapes.values():
        assert set(pair) == {"left", "right"} and min(pair.values()) > 0.
    assert tapes["calipers"]["right"] == row["measured_m"]["arm_circumference"]
    areas = row["upper_arm_area_m2"]
    assert areas["stand"]["right"] == before["arm_area_m2"]
    assert set(areas) == set(tapes)
    assert row["pose_weights"]["stand"] == weights
    rings = row["upper_arm_bind_ring"]
    assert set(rings) == {"left", "right"}
    for side, ring in rings.items():
        assert set(ring["poses"]) == set(areas)
        bind = ring["poses"]["bind"]
        assert abs(bind["signed_projected_area_m2"] - areas["bind"][side]) < 1.e-12
        assert max(map(abs, bind["axial_range_m"])) < 1.e-12
        # Read the global indices back against the actual GLB and verify
        # every saved edge fraction, independent of the local arm patch.
        a, b = arm_endpoints(valid.nodes, np.linalg.inv(valid.binds)[:, :3, 3], side)
        vertices = set(chart.arms[side][0])
        for i, j, t in ring["edges"]:
            assert i in vertices and j in vertices and i != j and 0. <= t <= 1.
            sample = (1.-t)*valid.vertices[i] + t*valid.vertices[j]
            assert abs((sample - .5*(a+b)) @ (a-b)) < 1.e-12
        a, b = arm_endpoints(valid.nodes, joints, side)
        assert follow_ring(points, ring["edges"], a, b) == ring["poses"]["stand"]
    for pose, sides in tapes.items():
        assert set(areas[pose]) == set(sides)
        for side, length in sides.items():
            assert 0. < 4*np.pi*areas[pose][side] <= length**2
    # Slide one arm and its pivots together into the trunk. The arm tape
    # and the centre of its ring still agree. Only the right gap changes.
    bent, pivots = controls.skin(0, 0.)
    gaps = row["surface_windows"]["calipers"]["lateral"]
    shift = 2.*gaps["right"]["gap_m"]
    bent[chart.arms["right"][0], 0] += shift
    pivots[[shoulder, elbow, wrist], 0] += shift
    shifted = chart.arm(bent, controls.nodes, pivots)
    assert abs(shifted["arm_circumference"]-tapes["calipers"]["right"]) < 1.e-9
    assert abs(shifted["arm_area_m2"]-areas["calipers"]["right"]) < 1.e-12
    moved = chart.surface.measure(bent, "calipers")
    assert not moved["clear"] and moved["windows"]["right"]["count"] > 0
    assert moved["lateral"]["left"] == gaps["left"]
    assert abs(moved["lateral"]["right"]["gap_m"]+gaps["right"]["gap_m"]) < 1.e-10
    print(json.dumps(dict(damage="arm through ribs", rejected=True, shift_m=shift,
                          contacts=moved["windows"]["right"]["count"])))
    # Break the right arm patch at the measured plane. The complete
    # surface (and thus the shaft test) is unchanged. The other arm must
    # still be measured and the incomplete result must fail.
    broken = copy(chart)
    broken.arms = chart.arms.copy()
    indices, faces = chart.arms["right"]
    h = (points[indices] - .5*(p+q)) @ (p-q)
    crossing = np.ptp((h[np.asarray(faces)] < 0.).astype(int), axis=1)
    index = int(np.flatnonzero(crossing)[0])
    broken.arms["right"] = indices, faces[:index] + faces[index+1:]
    partial = measure(models, broken, 5, "female", refs[5, "female"])
    assert "stand: open right upper arm section" in partial["error"]
    assert not partial["pass_arm_axes"] and partial["arm_axis_faces"] == row["arm_axis_faces"]
    assert partial["upper_arm_tape_m"]["stand"] == {"left": tapes["stand"]["left"]}
    assert partial["upper_arm_area_m2"]["stand"] == {"left": areas["stand"]["left"]}
    assert partial["upper_arm_bind_ring"]["left"] == rings["left"]
    if "right" in partial["upper_arm_area_m2"]["bind"]:
        assert partial["upper_arm_bind_ring"]["right"] == rings["right"]
    else:
        assert "right" not in partial["upper_arm_bind_ring"]
    assert partial["arm_errors"]["stand"]["right"]["arm_circumference"] == "open right upper arm section"
    assert partial["arm_by_pose_m"]["stand"]["arm_circumference"] is None
    for key in ("head", "shoulders", "trunk", "leg"):
        assert partial["ratio"][key] == row["ratio"][key]
        assert partial["residual"][key] == row["residual"][key]
    for field in ("arm_circumference", "arm_depth"):
        missing = field in partial["arm_errors"].get("calipers", {}).get("right", {})
        for report in ("measured_m", "ratio", "residual"):
            assert partial[report][field] == (None if missing else row[report][field])
    print(json.dumps(dict(damage="open right section", rejected=True, reason=partial["error"])))
    # Isolate cuts in the standing pose. Removing a triangle on only
    # one plane must not invalidate the other measurement or its units.
    height = points[indices, 1] - .5*(p[1]+q[1])
    horizontal = np.ptp((height[np.asarray(faces)] < 0.).astype(int), axis=1)
    for field, keep, cut in (("arm_depth", "arm_circumference", horizontal > crossing),
                             ("arm_circumference", "arm_depth", crossing > horizontal)):
        index = int(np.flatnonzero(cut)[0])
        broken.arms["right"] = indices, faces[:index] + faces[index+1:]
        reject(field+" strict", "open right upper arm section",
               lambda: broken.arm(points, valid.nodes, joints))
        errors = {}
        recovered = broken.arm(points, valid.nodes, joints, errors=errors)
        assert errors == {field: "open right upper arm section"}
        assert field not in recovered and recovered[keep] == before[keep]
        assert ("axis_clearance" in recovered) == (keep == "arm_circumference")
        assert ("arm_area_m2" in recovered) == (keep == "arm_circumference")
        values = {**row["measured_m"], field: None}
        result = ratios(values, allow_missing_arm=True)
        assert result == {**row["ratio"], field: None}
        reject("survey without "+field, "missing "+field, lambda: ratios(values))
        print(json.dumps(dict(damage="one missing plane", missing=field, kept=keep,
                              value_m=recovered[keep], rejected=True)))
    # Widen only one raised arm about the joint midpoint. Its section
    # must scale with the mesh, even with the same unmodified transforms.
    path = models / "girl-5-raised.glb"
    high = decode(path, json.loads(path.with_suffix(".glb.json").read_bytes()),
                  raised, chart, 5, "female", "raised")
    posed, heads = high.skin(0, 0.)
    middle = (heads[shoulder] + heads[elbow]) / 2
    right = chart.arms["right"][0]
    posed[right] = middle + 1.25 * (posed[right] - middle)
    for side, scale in (("right", 1.25), ("left", 1.)):
        section = chart.arm(posed, high.nodes, heads, side, lowered=False)
        actual = section["arm_circumference"]
        assert abs(actual - scale*tapes["raised"][side]) < 1.e-9, f"{side} tape missed change"
        assert abs(section["arm_area_m2"]-scale**2*areas["raised"][side]) < 1.e-12
        a, b = arm_endpoints(high.nodes, heads, side)
        tracked = follow_ring(posed, rings[side]["edges"], a, b)
        original = rings[side]["poses"]["raised"]
        for key, factor in (("length_m", scale), ("axial_range_m", scale),
                            ("signed_projected_area_m2", scale**2)):
            assert np.allclose(tracked[key], np.asarray(original[key])*factor, rtol=0., atol=1.e-12)
        print(json.dumps(dict(side=side, raised_scale=scale, tape_m=actual, area_m2=section["arm_area_m2"])))
    print(json.dumps(dict(unaltered=True, age=row["age"], sex=row["sex"])))


if __name__ == "__main__":
    if not __debug__:
        raise RuntimeError("enable assertions for these checks")
    check(Path(sys.argv[1]), Path(sys.argv[2]), Path(__file__).resolve().parents[1] / "assets/body.fpsolid")
