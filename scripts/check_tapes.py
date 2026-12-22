"""Reconstruct the bind tapes independently from the exported GLB triangles.

Use oriented face crossings and a polar-angle hull. No joint poses or skin
weights are applied to the raw POSITION attribute. Called by accept.py.
"""
from hashlib import sha256
import json
from math import atan2, dist, hypot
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


def section(vertices, faces, plane):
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
        path = []
        while True:
            i,j = edge
            f = h[i] / (h[i]-h[j])
            dx,dy,dz = (p + f*(q-p) - r for p,q,r in zip(vertices[i],vertices[j],(x,y,z)))
            path.append((u*dx+v*dy, -c*v*dx+c*u*dy+(a*v-b*u)*dz))
            edge = successor.pop(edge)
            if edge == start:
                break
        hits = sum(1 for (i,j),(k,l) in zip(path,path[1:]+path[:1])
                   if (j > 0) != (l > 0) and i-j*(k-i)/(l-j) > 0)
        if hits % 2:
            inside.append(path)
    return inside


def chest_clearance(vertices, waist, heads, plane, path):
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
    gaps = {}
    for side, i in [("left", 50), ("right", 76)]:
        a, b = heads[i], heads[i+2]
        if not a[2] > z > b[2]:
            raise ValueError(side+" upper arm misses chest level")
        f = (z-a[2]) / (b[2]-a[2])
        u = a[0] + f*(b[0]-a[0]) - x
        v = a[1] + f*(b[1]-a[1]) - y
        hits = [p + (v-q)*(r-p)/(s-q)
                for (p,q), (r,s) in zip(tape, tape[1:]+tape[:1])
                if (q > v) != (s > v)]
        if len(hits) != 2:
            raise ValueError(side+" arm outside chest depth")
        gap = u-max(hits) if side == "left" else min(hits)-u
        if not gap > 0:
            raise ValueError("chest tape includes "+side+" arm")
        gaps[side] = gap
    return gaps


def verify_tapes(invoke, root, profile, model, bind):
    measurements = invoke("measure", "--example", profile)
    assert measurements["posture"] == bind["frame"] == "fitted_bind"
    assert measurements["id"] == bind["id"]
    values = measurements["values"]
    vertices, faces = geometry(root / (profile + ".glb"), model)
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
        name = item["name"]
        paths = section(vertices, faces, item["plane"])
        assert item["candidates"] == len(paths)
        if len(paths) != 1:
            assert item["ring"] is None and values[name] is None and item["reason"]
            results.append(dict(name=name, missing=item["reason"]))
            continue
        path, = paths
        ring = item["ring"]
        assert values[name] == ring["tape_m"]
        tape, contour = perimeter(hull(path)), perimeter(path)
        results.append(dict(name=name, tape_m=tape, contour_m=contour,
                            tape_error_m=tape-values[name], contour_error_m=contour-ring["contour_m"]))
        if name == "chest_m":
            heads = [p["head_m"] for p in bind["landmarks"]]
            results[-1]["arm_axis_gaps_m"] = chest_clearance(
                vertices, waist, heads, item["plane"], path)
    with (root / (profile+"-tapes.json")).open("x") as stream:
        json.dump(dict(profile=profile, basis=bind["basis_sha256"], indexed_waist_m=loop,
                       loop_error_m=delta, sections=results), stream, indent=2)
    assert len(results) == len({t["name"] for t in results}) == 16
    assert all("missing" not in r and max(abs(r["tape_error_m"]),abs(r["contour_error_m"])) < 1e-5
               for r in results), results
