"""Reconstruct the bind tapes independently from the exported GLB triangles.

Use oriented face crossings and a polar-angle hull. No joint poses or skin
weights are applied to the raw POSITION attribute. Called by accept.py.
"""
from hashlib import sha256
import json
from math import atan2, dist, fsum, hypot
from pathlib import Path
import struct


def geometry(path, doc, *, with_heads=False):
    raw = path.read_bytes()
    base = 28 + struct.unpack_from("<I", raw, 12)[0]
    def read(index, component, kind, fmt):
        a = doc["accessors"][index]
        v = doc["bufferViews"][a["bufferView"]]
        assert a["componentType"] == component and a["type"] == kind
        assert "byteStride" not in v and "sparse" not in a
        offset = a.get("byteOffset", 0)
        size = a["count"] * struct.calcsize(fmt)
        assert v["buffer"] == 0 and 0 <= offset <= offset + size <= v["byteLength"]
        start = base + v.get("byteOffset", 0) + offset
        data = memoryview(raw)[start:start + size]
        assert len(data) == size
        return struct.iter_unpack(fmt, data)
    prim, = doc["meshes"][0]["primitives"]
    verts = [(x, -z, y) for x,y,z in read(prim["attributes"]["POSITION"], 5126, "VEC3", "<3f")]
    indices = (i for i, in read(prim["indices"], 5125, "SCALAR", "<I"))
    faces = list(zip(indices, indices, indices, strict=True))
    if not with_heads:
        return verts, faces
    # create emits the standing pose. The bind pivots come from inverse
    # bind matrices, never from the transforms of those posed nodes.
    skin, = doc["skins"]
    heads = []
    for m in read(skin["inverseBindMatrices"], 5126, "MAT4", "<16f"):
        assert m[:12] == (1,0,0,0, 0,1,0,0, 0,0,1,0) and m[15] == 1
        heads.append((-m[12], m[14], -m[13]))
    assert len(heads) == len(skin["joints"]) == 107
    return verts, faces, heads


def perimeter(points):
    return sum(dist(p, q) for p,q in zip(points, points[1:] + points[:1]))


def area(path):
    """Area of the closed skin contour in its orthonormal plane, in m²."""
    return abs(fsum(a*d-b*c for (a,b),(c,d) in zip(path, path[1:]+path[:1]))) / 2


def hull(points):
    start = min(points, key=lambda p: (p[1], p[0]))
    def angle(p):
        return atan2(p[1]-start[1], p[0]-start[0]), dist(start, p)
    result = []
    for x,y in sorted(set(points), key=angle):
        while len(result) > 1:
            (a,b),(c,d) = result[-2:]
            if (c-a)*(y-b) > (d-b)*(x-a):
                break
            result.pop()
        result.append((x,y))
    return result


def section(vertices, faces, plane, *, with_edges=False):
    """Return the enclosing paths, optionally with each point's edge and fraction."""
    x,y,z = plane["origin_m"]
    a,b,c = plane["normal"]
    h = [(i-x)*a+(j-y)*b+(k-z)*c for i,j,k in vertices]
    # Use the directed rise and fall of oriented triangles, never sort points
    # by angle around an assumed convex body or join two nearby limbs.
    successor = {}
    for i,j,k in faces:
        if (h[i] < 0) == (h[j] < 0) == (h[k] < 0):
            continue
        for u,v in ((i,j),(j,k),(k,i)):
            if h[u] < 0 <= h[v]:
                rising = (u,v)
            if h[v] < 0 <= h[u]:
                falling = (v,u)
        assert rising not in successor
        successor[rising] = falling
    norm = hypot(a,b)
    u,v = (-b/norm,a/norm) if norm else (1.,0.)
    inside = []
    while successor:
        start = edge = next(iter(successor))
        path, crossings = [], []
        while True:
            i,j = edge
            f = h[i] / (h[i]-h[j])
            if with_edges:
                crossings.append((i, j, f))
            dx,dy,dz = (p + f*(q-p) - r for p,q,r in zip(vertices[i],vertices[j],(x,y,z)))
            path.append((u*dx+v*dy, -c*v*dx+c*u*dy+(a*v-b*u)*dz))
            edge = successor.pop(edge)
            if edge == start:
                break
        hits = sum(1 for (i,j),(k,l) in zip(path,path[1:]+path[:1])
                   if (j > 0) != (l > 0) and i-j*(k-i)/(l-j) > 0)
        if hits % 2:
            inside.append((path, crossings) if with_edges else path)
    return inside


def chest_axes(vertices, waist, heads, plane, path):
    """Check the station and both upper-arm axes on a reconstructed section.

    The tape is the convex hull, so a line through an arm axis cuts a
    single interval. Return the horizontal gap to that interval in metres.
    """
    if plane["normal"] != [0, 0, 1]:
        raise ValueError("chest is not horizontal")
    x, y, z = plane["origin_m"]
    center = [sum(vertices[i][j] for i in waist) / len(waist) for j in range(3)]
    shoulders = [(a+b)/2 for a, b in zip(heads[50], heads[76], strict=True)]
    expected = [w + .6*(s-w) for w, s in zip(center, shoulders, strict=True)]
    if not dist(expected, (x, y, z)) < 1e-6:
        raise ValueError("chest station moved")
    tape = hull(path)
    gaps, errors = {}, {}
    for side, i in [("left", 50), ("right", 76)]:
        a, b = heads[i], heads[i+2]
        if not a[2] > z > b[2]:
            errors[side] = side+" upper arm misses chest level"
            continue
        f = (z-a[2]) / (b[2]-a[2])
        u = a[0] + f*(b[0]-a[0]) - x
        v = a[1] + f*(b[1]-a[1]) - y
        hits = [p + (v-q)*(r-p)/(s-q)
                for (p,q), (r,s) in zip(tape, tape[1:]+tape[:1])
                if (q > v) != (s > v)]
        if len(hits) != 2:
            errors[side] = side+" arm outside chest depth"
            continue
        gap = u-max(hits) if side == "left" else min(hits)-u
        if not gap > 0:
            errors[side] = "chest tape includes "+side+" arm"
        gaps[side] = gap
    return gaps, errors


def chest_clearance(vertices, waist, heads, plane, path):
    """Require both clearances for callers that need an isolated chest."""
    gaps, errors = chest_axes(vertices, waist, heads, plane, path)
    if errors:
        raise ValueError(next(iter(errors.values())))
    return gaps


def check_availability(item, value):
    ring, reason, n = item["ring"], item["reason"], item["candidates"]
    assert isinstance(n, int) and not isinstance(n, bool) and n >= 0, "candidate count"
    if ring is None:
        assert value is None and reason, "missing measurement"
        assert (reason == "open_contour" or
                reason == "no_enclosing_contour" and n == 0 or
                reason == "multiple_enclosing_contours" and n > 1 or
                reason in ("chest_includes_arm", "upper_arm_axis_unavailable")
                and item["name"] == "chest_m" and n == 1), "missing reason"
    else:
        assert reason is None and n == 1 and ring["contains_origin"] is True, "ambiguous measurement"
        assert value == ring["tape_m"] and 0 < value <= ring["contour_m"]+1e-10


def compare_cut(vertices, waist, heads, item, value, paths):
    """Log why a tape failed, even when a single closed loop was withheld."""
    check_availability(item, value)
    name = item["name"]
    assert item["candidates"] == len(paths), "candidate count"
    row = dict(name=name, side=item["side"], candidates=len(paths), missing=item["reason"])
    if len(paths) != 1:
        return row
    path, = paths
    if name == "chest_m":
        gaps, errors = chest_axes(vertices, waist, heads, item["plane"], path)
        row["arm_axis_gaps_m"] = gaps
        if errors:
            row.update(arm_errors=errors, arm_error=next(iter(errors.values())))
    ring = item["ring"]
    if ring is None:
        return row
    tape, trace, surface = perimeter(hull(path)), perimeter(path), area(path)
    row.update(tape_m=tape, contour_m=trace, area_m2=surface, tape_error_m=tape-value,
               contour_error_m=trace-ring["contour_m"], area_error_m2=surface-ring["area_m2"])
    return row


def failed_cut(row):
    # Apply the same file-rounding distance budget to the area difference
    # divided by the length of the reconstructed skin contour.
    return bool(row["missing"] or "arm_error" in row or not (
        abs(row["tape_error_m"]) < 1e-5 and abs(row["contour_error_m"]) < 1e-5
        and abs(row["area_error_m2"]) < 1e-5 * row["contour_m"]))


def verify_tapes(invoke, root, profile, model, bind):
    measurements = invoke("measure", "--example", profile)
    assert measurements["posture"] == bind["frame"] == "fitted_bind"
    extras = model["asset"]["extras"]
    assert measurements["id"] == bind["id"] == extras["id"]
    assert measurements["model"] == bind["model"] == extras["model"]
    assert measurements["basis_sha256"] == extras["shapeBasis"]
    values = measurements["values"]
    vertices, faces, heads = geometry(root / (profile + ".glb"), model, with_heads=True)
    assert all(dist(p, joint["head_m"]) < 1e-6
               for p, joint in zip(heads, bind["landmarks"], strict=True)), "bind pivots"
    waist = measurements["waist_vertex_indices"]
    # Verify the entire ordered material loop in the independently decoded
    # SCLBODY4 pack. It has one sample per meridian of the 160-column trunk.
    raw = (Path(__file__).resolve().parents[1] / "assets/body.fpsolid").read_bytes()
    assert sha256(raw).hexdigest() == bind["basis_sha256"] == measurements["basis_sha256"]
    magic, size = struct.unpack_from("<8sI", raw)
    assert magic == b"SCLBODY4"
    assert waist == json.loads(raw[12:12+size])["waist"]
    assert len(waist) == len(set(waist)) == 160
    edges = {(u,v) for i,j,k in faces for u,v in ((i,j),(j,k),(k,i))}
    assert all(pair in edges for pair in zip(waist, waist[1:]+waist[:1]))
    loop = perimeter([vertices[i] for i in waist])
    delta = abs(values["waist_loop_m"]-loop)
    # Compare bind geometry after f64 -> f32 export. A 0.01 mm budget allows
    # accumulated coordinate rounding and sloped intersections along a tape.
    assert delta < 1e-5
    results = []
    for item in measurements["sections"]:
        paths = section(vertices, faces, item["plane"])
        results.append(compare_cut(vertices, waist, heads, item, values[item["name"]], paths))
    with (root / (profile+"-tapes.json")).open("x") as stream:
        json.dump(dict(profile=profile, id=bind["id"], model=measurements["model"],
                       basis=bind["basis_sha256"], posture=bind["frame"], indexed_waist_m=loop,
                       loop_error_m=delta, sections=results), stream, indent=2, allow_nan=False)
    assert len(results) == len({t["name"] for t in results}) == 16
    assert not any(map(failed_cut, results)), results
