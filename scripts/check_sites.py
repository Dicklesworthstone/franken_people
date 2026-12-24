"""Reconstruct fixed material sites from delivered GLB data in body coordinates.

Use study_sites.py for the complete CLI experiment. Numerical bounds below
are for decoding binary32 animation, not for qualifying contact in a solver.
"""
from hashlib import sha256
import json
from struct import pack

import numpy as np

from check_motion_surface import Export

# The fixture uses 4 Hz keys, triangles of millimetre scale and metre-scale
# coordinates. Check position, its time derivative and the directions
# inferred from differences of rounded vertices separately.
READBACK_LIMITS = dict(vertex_m=1e-6, point_m=1e-6, normal_rad=0.0015,
                       speed_m_s=1e-5, turn_rad_s=0.015, stretch=0.0015)
FRAME = "body_world_x_left_y_posterior_z_up"


def need(ok, message):
    if not ok:
        raise ValueError(message)


def xyz(p):
    """Undo glTF [X,Z,-Y]. Determinant +1, so keep the triangle winding."""
    return np.asarray(p)[..., [0, 2, 1]] * [1, -1, 1]


def norm(p):
    return np.linalg.norm(p, axis=-1)


def unit(p):
    size = norm(p)
    need((size > 0).all() and np.isfinite(size).all(), "degenerate triangle")
    return p / size[..., None]


def dot(p, q):
    return (p*q).sum(axis=-1)


def angle(a, b):
    return np.arctan2(norm(np.cross(a, b)), dot(a, b))


def topology(model):
    """Hash every ordered corner, including patches outside the sample."""
    table = np.asarray(model.faces)
    need(table.ndim == 2 and table.shape[1] == 3 and table.dtype.kind in "iu"
         and (table >= 0).all() and (table < len(model.vertices)).all(), "invalid source topology")
    h = sha256(pack("<Q", len(model.vertices)))
    h.update(table.astype("<u4", copy=False).tobytes())
    return h.hexdigest()


def validate_source(model, saved):
    fingerprint = topology(model)
    for name, site in saved.items():
        surface = site["surface"]
        need(site["schema"] == "frankenpeople.site/1" and surface["topology_sha256"] == fingerprint,
             f"{name} different source topology")
        indices(model, "Fitted surface", site, True)
        keys = [site["schema"], surface["model"], surface["basis_sha256"], fingerprint, surface["fit_id"]]
        h = sha256(b"".join(key.encode()+b"\0" for key in keys))
        h.update(pack("<Q3d", site["triangle"], *site["barycentric"]))
        need(site["id"] == "site1_"+h.hexdigest(), f"{name} inconsistent site fingerprint")


def identity_mapping(site, address, level):
    """The unchanged triangle chart has no secondary draws or additional owners."""
    surface = {k: site["surface"][k] for k in ("model", "basis_sha256", "topology_sha256", "fit_id")}
    blob = json.dumps(["frankenpeople.map/1", surface, level, None], separators=(",", ":")).encode()
    mesh = "collider" if level == "collider" else "Fitted surface"
    need(address["map_sha256"] == sha256(blob).hexdigest() and address["mesh"] == mesh
         and address["primitive"] == 0 and not address["other_owners"]
         and address["triangle"] == site["triangle"] and address["barycentric"] == site["barycentric"],
         f"changed {level} identity map")


def evaluate(rest, frames, b, times):
    """Compute position, normal, velocity, rotation and stretch from triangle tracks."""
    b = np.asarray(b, dtype=float)
    times = np.asarray(times)
    need(times.ndim == 1 and len(times) >= 2 and np.isfinite(times).all() and
         (np.diff(times) > 0).all(), "missing or unordered sample times")
    need(b.shape == (3,) and (b >= 0).all() and abs(b.sum()-1) <= 2e-15, "invalid weights")
    need(frames.shape == (len(times), 3, 3) and rest.shape == (3, 3), "wrong triangle shape")
    # The edge matrix is 3 by 2. Its product with the bind pseudoinverse
    # acts on the tangent plane; ignore the transverse zero singular value.
    base = (rest[1:] - rest[0]).T
    need(np.linalg.matrix_rank(base) == 2, "collapsed bind patch")
    edges = frames[:, 1:] - frames[:, :1]
    a, c = edges[:, 0], edges[:, 1]
    n = unit(np.cross(a, c))
    stretches = np.linalg.svd(edges.transpose(0, 2, 1) @ np.linalg.pinv(base),
                              compute_uv=False)[:, [1, 0]]
    p = np.einsum("i,tij->tj", b, frames)
    speed = np.gradient(p, times, axis=0)
    # Solve n' dot e = -n dot e' for each edge, n' dot n = 0.
    # Differentiate the fitted first tangent as a normalized vector.
    da, dc = np.gradient(edges, times, axis=0).transpose(1, 0, 2)
    equations = np.stack([a, c, n], axis=1)
    rhs = np.column_stack([-dot(n, da), -dot(n, dc), np.zeros(len(n))])
    dn = np.linalg.solve(equations, rhs[..., None])[..., 0]
    u = unit(a)
    du = (da - u * dot(da, u)[:, None]) / norm(a)[:, None]
    spin = np.cross(n, dn) + n * dot(np.cross(n, u), du)[:, None]
    return dict(vertices=frames, point=p, normal=n, speed=speed, turn=spin, stretch=stretches)


def differences(a, b):
    return dict(vertex_m=norm(a["vertices"]-b["vertices"]).max(axis=1),
                point_m=norm(a["point"]-b["point"]),
                normal_rad=angle(a["normal"], b["normal"]),
                speed_m_s=norm(a["speed"]-b["speed"]),
                turn_rad_s=norm(a["turn"]-b["turn"]),
                stretch=np.abs(a["stretch"]-b["stretch"]).max(axis=1))


def reported(rows, column):
    def vector(*keys):
        values = []
        for row in rows:
            value = row[column]
            for key in keys:
                value = value[key]
            values.append(value)
        return np.asarray(values, dtype=float)
    times = np.asarray([row["time_s"] for row in rows])
    windows = np.column_stack([np.r_[times[0], times[:-1]], np.r_[times[1:], times[-1]]])
    need(np.array_equal(vector("motion", "interval_s"), windows), "wrong differentiation interval")
    v = vector("vertices_m")
    n = vector("normal")
    u = unit(v[:, 1]-v[:, 0])
    expected = unit(np.cross(u, v[:, 2]-v[:, 0]))
    need(np.allclose(n, expected, rtol=0, atol=1e-12)
         and np.allclose(vector("tangents"), np.stack([u, np.cross(n, u)], axis=1), rtol=0, atol=1e-12),
         "wrong patch orientation")
    need(np.allclose(vector("motion", "vertices_m_s"), np.gradient(v, times, axis=0), rtol=0, atol=1e-12),
         "wrong vertex velocity")
    return dict(vertices=v, point=vector("point_m"), normal=n,
                speed=vector("motion", "material_m_s"), turn=vector("motion", "angular_rad_s"),
                stretch=vector("stretch"))


def check_values(values, label):
    for key, v in values.items():
        need(v.ndim == 1 and len(v) > 0 and np.isfinite(v).all(), f"{label} missing {key}")
        worst = int(v.argmax())
        need(v[worst] <= READBACK_LIMITS[key],
             f"{label} {key} at sample {worst} differs by {v[worst]:.9g}")


def indices(model, name, address, source):
    need(address["primitive"] == 0, "wrong primitive")
    need(name == ("Fitted surface" if source else address["mesh"]), "wrong draw")
    face = address["triangle"]
    need(type(face) is int and 0 <= face < len(model.faces), "invalid triangle")
    vertices = model.faces[face]
    if source:
        need(vertices.tolist() == address["vertices"], "source triangle changed")
    return vertices


def decode(path, level):
    # The separate nail call has different UVs and no morph targets.
    # Read both with the same bytes and skin but preserve their own indices.
    names = ["body", "nails"] if level == "person" else ["Fitted surface"]
    blob = path.read_bytes()
    models = {}
    for name in names:
        model = Export(path, shared_meshes=[name] if level == "person" else None, blob=blob)
        doc = model.doc
        mesh, = [m for m in doc["meshes"] if m["name"] == name]
        draw, = mesh["primitives"]
        need(doc["accessors"][draw["indices"]]["count"] == 3*len(model.faces), "unexpected extra draw")
        need(model.groups == (3 if level == "full_weights" else 1), "wrong influence count")
        need(model.times is not None, "no animation")
        if models:
            need(np.array_equal(model.times, next(iter(models.values())).times), "different draw clocks")
        models[name] = model
    extras = model.doc["asset"]["extras"]
    if level != "person":
        expected = "all_nine" if level == "full_weights" else "rigid_four_normalized"
        need(extras["weights"] == expected, "wrong weight representation")
    return models, extras


def reconstruct(models, addresses, source):
    """Collect posed corners, once per frame and draw for all sampled patches."""
    tracks = {}
    for mesh, model in models.items():
        owners = {k: a for k, a in addresses.items()
                  if mesh == ("Fitted surface" if source else a["mesh"])}
        if not owners:
            continue
        faces = np.stack([indices(model, mesh, a, source) for a in owners.values()])
        rest = xyz(model.vertices[faces])
        poses = np.stack([xyz(model.skin(k, 0)[0][faces]) for k in range(len(model.times))])
        for i, (key, address) in enumerate(owners.items()):
            tracks[key] = evaluate(rest[i], poses[:, i], address["barycentric"], model.times)
    need(tracks.keys() == addresses.keys(), "missing or unknown draw")
    return tracks


def validate_index(report, saved, extras, times, level):
    need(report["schema"] == "frankenpeople.sites/1" and report["target"] == level,
         "wrong site protocol or target")
    names = [s["name"] for s in report["sites"]]
    need(len(names) == len(saved) and set(names) == saved.keys(), "lost or repeated site")
    coverage = {}
    mapped = {}
    poses = None
    fingerprint = None
    for item in report["sites"]:
        name = item["name"]
        trace = item["trace"]
        site, address, rows = trace["site"], trace["mapping"], trace["samples"]
        need(item["capture"] is None and site == saved[name], f"{name} moved to a new address")
        need(site["correspondence"] == "unestablished", "unsupported anatomical claim")
        surface = site["surface"]
        need((surface["model"], surface["fit_id"], surface["basis_sha256"]) ==
             (extras["model"], extras["id"], extras["shapeBasis"]), "different fit")
        need(trace["coordinate_frame"] == FRAME, "changed frame")
        need(trace["note"] == extras["note"] and trace["playback"] == extras["playback"],
             f"{name} lost motion provenance")
        need(np.array_equal([r["time_s"] for r in rows], times), "changed time grid")
        keys = [r["pose_sha256"] for r in rows]
        if poses is None:
            poses = keys
        need(keys == poses and all(len(k) == 64 for k in keys), "different site poses")
        need(address["target"] == level, "different target")
        supported = address["coverage"] == "mapped"
        row = coverage.setdefault(site["region"], dict(requested=0, mapped=0))
        row["requested"] += 1
        row["mapped"] += int(supported)
        if supported:
            if fingerprint is None:
                fingerprint = address["map_sha256"]
            need(address["map_sha256"] == fingerprint and len(fingerprint) == 64, "different maps")
            if level in ("full_weights", "four_weights", "collider"):
                identity_mapping(site, address, level)
            need(address["source_id"] == site["id"] and address["source_triangle"] == site["triangle"]
                 and address["source_barycentric"] == site["barycentric"]
                 and address["uncertainty_m"] == site["uncertainty_m"], "lost original coordinates")
            need(all(r["projected"] is not None and r["error"] is not None for r in rows),
                 "missing projected sample")
            mapped[name] = address
        else:
            need(address["coverage"] == "unsupported" and address["reason"]
                 and all(r["projected"] is None and r["error"] is None for r in rows),
                 "missing correspondence must not produce a measurement")
    summary = {row["region"]: dict(requested=row["requested"], mapped=row["mapped"])
               for row in report["coverage"]}
    need(len(summary) == len(report["coverage"]) and coverage == summary, "incorrect regional coverage")
    return mapped


def check_transfers(rows, loads, saved, expected):
    """Check two origins and virtual work independently of the reported residuals."""
    need(len(loads) == len(expected), "lost or added load")
    for record, request in zip(loads, expected, strict=True):
        sample = rows[request["sample"]]
        patch = sample["source"]
        p, n = np.array(patch["point_m"]), np.array(patch["normal"])
        velocity = patch["motion"]
        omega = np.array(velocity["angular_rad_s"])
        v = np.array(velocity["vertices_m_s"])
        b = np.array(saved["barycentric"])
        x = np.array(patch["vertices_m"])
        force = np.array(request["load"]["force_n"])
        origin = np.array(request["load"]["origin_m"])
        axes = np.array([*patch["tangents"], n])
        offset = request["load"]["offset"]
        r = np.array(offset["local_m"]) @ axes
        dr = np.array(offset["rate_m_s"]) @ axes
        slip = np.array(request["load"]["query_weight_rates_s_inv"]) @ x
        f = np.array(record["vertex_forces_n"])
        couple = np.array(record["couple_nm"])
        power = record["power"]

        def close(a, b):
            need(np.allclose(a, b, atol=5e-12, rtol=0), "inconsistent transferred force, moment or work")

        need(record["applied"] == request["load"] and record["site"] == saved
             and record["time_s"] == sample["time_s"] and record["coordinate_frame"] == FRAME
             and record["pose_sha256"] == sample["pose_sha256"], "load changed frame or site")
        close(record["point_m"], p+r)
        close(f, np.outer(b, force))
        close(f.sum(axis=0), force)
        close(record["resultant_n"], force)
        close(couple, np.cross(r, force))
        for base in (origin, np.array([-0.32, 0.4, 0.85])):
            total = np.cross(x-base, f).sum(axis=0) + couple
            close(total, np.cross(p+r-base, force))
            close(total, record["moment_nm"] + np.cross(origin-base, force))
        close(power["material_m_s"], b@v)
        close(power["sliding_m_s"], slip)
        close(power["query_only_w"], slip@force)
        close(power["proxy_m_s"], b@v + np.cross(omega, r) + dr)
        close(power["vertex_w"], np.sum(f*v))
        close(power["couple_w"], omega@couple)
        close(power["offset_change_w"], dr@force)
        close(power["proxy_w"], np.dot(power["proxy_m_s"], force))
        close(power["proxy_w"], np.sum(f*v) + omega@couple + dr@force)


def compare(tracks, full, item, loads):
    trace, name = item["trace"], item["name"]
    rows = trace["samples"]
    source = reported(rows, "source")
    a = differences(source, full[name])
    check_values(a, name+" source")
    check_transfers(rows, item["loads"], trace["site"], loads)
    result = dict(source_readback={k: v.tolist() for k, v in a.items()})
    if name in tracks:
        dest = reported(rows, "projected")
        b = differences(dest, tracks[name])
        check_values(b, name+" target")
        # Distinguish representation error from rounding in either file.
        estimated = differences(source, dest)
        measured = differences(full[name], tracks[name])
        fields = dict(point_m="distance_m", normal_rad="normal_rad", speed_m_s="material_m_s",
                      turn_rad_s="angular_rad_s", stretch="max_stretch_difference")
        for key, field in fields.items():
            need(np.allclose(estimated[key], [r["error"][field] for r in rows], rtol=0, atol=1e-12),
                 f"{name} wrong {field}")
        result.update(target_readback={k: v.tolist() for k, v in b.items()},
                      representation={k: measured[k].tolist() for k in fields})
    return result
