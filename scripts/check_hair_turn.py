"""Reopen a head turn and measure scalp ribbons in the moving frame of the head.

people portrait --example woman --hair bob --clip scripts/hair-turn.json --fps 30 -o bob.glb
python3 -B scripts/check_hair_turn.py bob.glb

Uses NumPy and SciPy. The usual pass takes every sixth key and every fifth scalp
vertex, as in the focused Rust test. --dense takes every vertex at every key.
Depth is a signed projection on the nearest skin vertex normal. The report
keeps the size of the search window and counts of unobserved points. Both
passes check taper, weights, folds and pinna crossings at bind. The dense
pass repeats the fold and crossing checks at each delivered key.
"""
import argparse
from hashlib import sha256
import json
from pathlib import Path
import sys
from time import monotonic

import numpy as np
from scipy.spatial import cKDTree

from check_hair_ears import crossings, ear_indices
from check_motion_surface import Export, interpolate, rotation


# The terminal strips on a neutral portrait are the separate brow and
# lash studies. Loose hair starts at palette entry len(model.joints).
LASHES = 2 * (118 + 64)
SWING_MM = {"bob": 8., "ponytail": 40.}
DEPTH_MM = 1.5
REACH_MM = 4.


def need(value, message):
    if not value:
        raise ValueError(message)


def length(a):
    return np.linalg.norm(a, axis=-1)


def scalp(indices, count, brows):
    """Return each scalp ribbon's start and the end of the last ribbon."""
    quads = indices.astype(np.int64).reshape(-1, 6)
    need(len(quads) and brows > 0 and count % 2 == 0, "no hair or brows")
    # Each next quad either shares the last two points or starts a new strip.
    start = quads[:, 0]
    step = np.diff(start)
    need(start[0] == 0 and start[-1] + 4 == count and np.isin(step, (2, 4)).all()
         and np.array_equal(quads, start[:, None] + [0, 1, 2, 2, 1, 3]), "broken hair ribbons")
    first = start[np.r_[True, step == 4]]
    stop = len(first) - brows - LASHES
    stations = np.diff(np.r_[first, count]) // 2
    need(stop > 0 and (stations[stop:-LASHES] == 5).all()
         and (stations[-LASHES:] == 6).all(), "missing scalp or unexpected brows and lashes")
    return first[:stop], int(first[stop])


def palette(model, skin, head):
    """The second skin lists palette slots. Animation channels use node indices."""
    base = len(model.joints)
    ids = skin["joints"]
    bind = model.read(skin["inverseBindMatrices"]).reshape(-1, 4, 4).transpose(0, 2, 1)
    need(ids[:base] == model.joints and len(set(ids)) == len(ids) == len(bind)
         and np.array_equal(bind[:base], model.binds), "changed rig in hair skin")
    parents = {c: i for i, node in enumerate(model.nodes) for c in node.get("children", [])}
    slot = {node: i for i, node in enumerate(ids)}
    at = np.linalg.inv(bind)[:, :3, 3]
    links = []
    attached = {head}
    for node in sorted(ids[base:]):
        data = model.nodes[node]
        need(parents[node] in attached and data["name"].startswith("hair")
             and not ({"matrix", "scale"} & data.keys()), "hair link outside the head chain")
        # These exports use parallel axes in bind. Reconstruct the child
        # offset from the two f32 inverse binds, in metres.
        here = slot[node]
        offset = at[here] - at[slot[parents[node]]]
        need(np.array_equal(bind[here, :, :3], np.eye(4)[:, :3]) and bind[here, 3, 3] == 1.
             and np.allclose(offset, data["translation"], rtol=0, atol=1e-6), "detached hair link")
        turns = model.channels.get((node, "rotation"))
        need(turns is not None and turns.shape == (len(model.times), 4)
             and (node, "translation") not in model.channels
             and np.allclose(length(turns), 1., rtol=0, atol=1e-6), "missing or invalid hair turns")
        links.append((node, parents[node], data["translation"], turns))
        attached.add(node)
    return bind, links


def frame(body, links, ids, key, fraction=0.):
    """Apply each local hair rotation at the same instant as its parent."""
    need(0 <= fraction < 1, "invalid hair key fraction")
    world = dict(enumerate(body))
    for node, parent, offset, turns in links:
        local = np.eye(4)
        local[:3, 3] = offset
        turn = turns[key]
        if fraction:
            turn = interpolate(turn, turns[key+1], fraction, "rotation")
        local[:3, :3] = rotation(turn)
        world[node] = world[parent] @ local
    return np.stack([world[n] for n in ids])


def pose(points, joints, weights, matrices, *, normals=False):
    """Only rigid joint transforms appear here. Rotate normal directions without translation."""
    out = np.zeros_like(points)
    for index, weight in zip(joints.T, weights.T, strict=True):
        use = weight > 0
        active = matrices[index[use]]
        part = np.einsum("ijk,ik->ij", active[:, :3, :3], points[use])
        if not normals:
            part += active[:, :3, 3]
        out[use] += weight[use, None] * part
    if normals:
        size = length(out)
        need((size > 0).all(), "missing skin normal")
        out /= size[:, None]
    need(np.isfinite(out).all(), "invalid posed values")
    return out


def tail_starts(roots, stop, joints, base, *, extras=None):
    """Separate the swinging tail and its closed band from the pulled and fine hairs."""
    # A missing version identifies the original 20-station export. Don't
    # infer the revision from a damaged index or an arbitrary row count.
    rows = 20
    if extras is not None and "groom" in extras:
        need(extras["groom"] == "frankenpeople.groom/2", "unknown tail groom")
        rows = 57
    count = np.diff(np.r_[roots, stop]) // 2
    hanging = np.maximum.reduceat((joints[:stop] >= base).any(axis=1), roots)
    # The 36 segments in the band share a single strip immediately
    # after the last moving hair. All the other strips start in skin.
    bands = np.flatnonzero(count == 37)
    need(len(bands) == 1, "missing or repeated tail band")
    ring = bands[0]
    first = np.flatnonzero(hanging)
    need(len(first) and np.array_equal(first, np.arange(first[0], ring))
         and (count[first] == rows).all(), "missing tail or misplaced band")
    hanging[ring] = True
    return hanging


def ribbon_taper(points, first):
    """Can each strip have nonincreasing widths before rounding to float32?"""
    rows = points.reshape(-1, 2, 3)
    packed = rows.astype(np.float32)
    need(np.isfinite(packed).all() and np.array_equal(rows, packed), "invalid ribbon positions")
    need((rows[:, 0] != rows[:, 1]).any(axis=1).all(), "collapsed ribbon row")
    # The original coordinate lies between the midpoints to the next
    # two floats. Bound the distance between the two boxes in metres.
    lo, hi = [(rows + np.nextafter(packed, np.float32(end)).astype(float)) / 2
              for end in (-np.inf, np.inf)]
    a = lo[:, 0] - hi[:, 1]
    b = hi[:, 0] - lo[:, 1]
    lower = length(np.maximum(0., np.maximum(a, -b)))
    upper = length(np.maximum(abs(a), abs(b)))
    need(np.isfinite(upper).all(), "unbounded ribbon width")

    # A series of small increases may be conclusive together even if
    # every adjacent pair overlaps. Start over on each strip, including the band.
    starts = first // 2
    counts = np.diff(np.r_[starts, len(rows)])
    gaps = np.zeros(len(first))
    overlap = 0
    for count in np.unique(counts):
        strips = np.flatnonzero(counts == count)
        at = starts[strips, None] + np.arange(count)
        low, high = lower[at], upper[at]
        ceiling = np.minimum.accumulate(high, axis=1)
        gaps[strips] = np.max(low[:, 1:] - ceiling[:, :-1], axis=1)
        overlap += int(np.count_nonzero((low[:, 1:] <= high[:, :-1]) & (low[:, :-1] <= high[:, 1:])))
    bad = np.flatnonzero(gaps > 0.)
    return dict(strips=len(first), steps=len(rows)-len(first), overlapping_steps=overlap,
                inverted_strips=len(bad), first_inverted=int(bad[0]) if len(bad) else None,
                max_increase_lower_bound_mm=1000 * float(gaps.max(initial=0.)))


def check_weight_format(attr, accessors):
    """The turn reader skins four slots and reads the stored integers directly."""
    sets = {key for key in attr if key.startswith(("JOINTS_", "WEIGHTS_"))}
    need(sets == {"JOINTS_0", "WEIGHTS_0"}, "expected one set of hair joints and weights")
    joints = accessors[attr["JOINTS_0"]]
    weights = accessors[attr["WEIGHTS_0"]]
    need(joints.get("normalized", False) is False and weights.get("normalized") is True,
         "expected integer hair joints and normalized weights")


def paired_binding(joints, raw):
    """Both ends of a row must follow the same mix of joints."""
    # Most pairs agree byte for byte. For the rest, sum the integer
    # shares per joint so slot order and repeated joints do not matter.
    same = (joints[::2] == joints[1::2]).all(1) & (raw[::2] == raw[1::2]).all(1)
    check = np.flatnonzero(~same)
    for start in range(0, len(check), 4096):
        rows = check[start:start+4096]
        delta = np.zeros((len(rows), 256), np.int32)
        index = np.arange(len(rows))[:, None]
        for side, sign in enumerate([1, -1]):
            i = 2*rows + side
            np.add.at(delta, (index, joints[i]), sign * raw[i].astype(np.int32))
        same[rows] = (delta == 0).all(1)
    split = np.flatnonzero(~same)
    return dict(rows=len(same), split_rows=len(split), first_split_row=int(split[0]) if len(split) else None)


def ribbon_turns(points, first, tail=None):
    """Inspect the two wound triangles in each segment, including their diagonal."""
    rows = np.asarray(points, dtype=np.float64).reshape(-1, 2, 3)
    starts = first // 2
    counts = np.diff(np.r_[starts, len(rows)])
    need(len(first) and starts[0] == 0 and (first % 2 == 0).all() and (counts >= 2).all()
         and np.isfinite(rows).all(), "invalid ribbon rows")
    owner = np.repeat(np.arange(len(first)), counts)
    left = np.flatnonzero(owner[:-1] == owner[1:])
    strip = owner[left]

    def dot(a, b):
        return np.einsum("ij,ij->i", a, b)

    # The index order is A B C, C B D. Merely comparing the two width
    # directions misses folds at sharp bends and on short, wide segments.
    across = np.empty(len(left), bool)
    flat = np.empty_like(across)
    folded = np.empty_like(across)
    for base in range(0, len(left), 32768):
        block = slice(base, base + 32768)
        i = left[block]
        a, b = rows[i, 0], rows[i, 1]
        c, d = rows[i+1, 0], rows[i+1, 1]
        u = np.cross(b-a, c-a)
        v = np.cross(b-c, d-c)
        across[block] = dot(b-a, d-c) <= 0
        flat[block] = (dot(u, u) == 0) | (dot(v, v) == 0)
        folded[block] = (dot(u, v) <= 0) & ~flat[block]

    def group(which):
        keep = which[strip]
        bad = np.flatnonzero(keep & (flat | folded | across))
        location = None
        if len(bad):
            k = bad[0]
            location = dict(strip=int(strip[k]), segment=int(left[k]-starts[strip[k]]))
        return dict(strips=int(which.sum()), segments=int(keep.sum()),
                    reversed_widths=int((keep & across).sum()), degenerate=int((keep & flat).sum()),
                    opposing_faces=int((keep & folded).sum()), first_bad_pair=location)

    if tail is None:
        return dict(rooted=group(np.ones(len(first), bool)))
    need(len(tail) == len(first) and tail.sum() >= 2, "missing tail or band")
    ring = np.zeros(len(first), bool)
    ring[np.flatnonzero(tail)[-1]] = True
    return dict(rooted=group(~tail), tail=group(tail & ~ring), band=group(ring))


def strand_profile(points_mm, first, tail, tie_mm=None):
    """Measure bind-space centreline steps within each strip, never between strips."""
    centre = points_mm.reshape(-1, 2, 3).mean(axis=1, dtype=np.float64)
    ends = np.r_[first[1:] // 2, len(centre)]
    owner = np.repeat(np.arange(len(first)), ends - first // 2)
    same = owner[:-1] == owner[1:]
    steps = length(np.diff(centre, axis=0)[same])
    strip = owner[:-1][same]
    need(len(steps) and np.isfinite(steps).all(), "invalid strand steps")

    def group(mask):
        chosen = np.flatnonzero(mask[strip])
        need(len(chosen), "empty strand group")
        longest = chosen[steps[chosen].argmax()]
        return dict(strips=int(mask.sum()), segments=len(chosen),
                    max_step_mm=float(steps[longest]), longest_strip=int(strip[longest]),
                    over_32_mm=int((steps[chosen] > 32.).sum()))

    if tail is None:
        return dict(rooted=group(np.ones(len(first), bool)))
    # tail_starts includes the closed band as the last off-scalp
    # strip. It has neither a follicle nor a free tip.
    tied = np.flatnonzero(tail)
    need(len(tied) >= 2, "no free tail")
    loose = tail.copy()
    loose[tied[-1]] = False
    tips = centre[ends[loose] - 1, 1]  # glTF Y up, before posing
    above = tips - tips.min()
    # The pulled strips precede the loose tail. Fine edge hairs come
    # after its band. A pulled strip can finish as a short temple wisp.
    count = int(tied[0])
    need(count > 0 and tie_mm is not None and np.isfinite(tie_mm).all(), "missing pulled hair or tie")
    gap = length(centre[ends[:count] - 1] - tie_mm)
    pulled = dict(strips=count, outside_12_mm=int((gap > 12.).sum()),
                  furthest_strip=int(gap.argmax()), furthest_from_tie_mm=float(gap.max()))
    return dict(rooted=group(~tail), pulled=pulled, band_strip=int(tied[-1]),
                tail=dict(**group(loose), tip_range_mm=float(above.max()),
                          within_lowest_1_mm=int((above <= 1.).sum())))


def roots_at_rest(positions, roots, skin, normals, tie_mm=None, tail=None):
    """The separate tail starts at the tie. Its attachment is a cluster off the scalp."""
    middle = (positions[roots] + positions[roots + 1]) / 2
    distances, i = cKDTree(skin).query(middle)
    height = np.einsum("ij,ij->i", middle - skin[i], normals[i])
    on = (np.abs(height) <= 1.) & (distances < REACH_MM)
    loose = middle[~on]
    off = ~on
    wrong = int(np.count_nonzero(off != tail)) if tail is not None else len(loose)
    spread = float(length(loose - loose.mean(0)).max()) if len(loose) else 0.
    far = float(length(loose - tie_mm).max()) if len(loose) and tie_mm is not None else None
    # The ring itself is a strip. A tight cluster away from the first
    # exported hinge is still a detached tail.
    passed = wrong == 0
    if tie_mm is not None:
        passed = passed and far is not None and spread <= 12. and far <= 12. and len(loose) < len(roots)
    return dict(strip_starts=len(roots), on_scalp=int(on.sum()), off_scalp=len(loose),
                misplaced_starts=wrong, cluster_radius_mm=spread, furthest_from_tie_mm=far, passed=passed)


def clearance(points_mm, skin_mm, normals, neck_mm):
    """Match the moving test's height window and keep every denominator."""
    above = np.flatnonzero(points_mm[:, 1] > neck_mm)
    distance, ids = cKDTree(skin_mm).query(points_mm[above], distance_upper_bound=REACH_MM)
    near = distance < REACH_MM
    need(near.any(), "no hair near the moving head")
    indices = above[near]
    closest = ids[near]
    offset = points_mm[indices] - skin_mm[closest]
    depth = np.einsum("ij,ij->i", offset, normals[closest])
    hit = depth.argmin()
    return dict(tested=len(points_mm), below_neck=len(points_mm)-len(above), beyond=len(above)-len(indices),
                observed=len(indices), lowest_mm=float(depth[hit]), point=int(indices[hit]),
                skin_vertex=int(closest[hit]), vertex_distance_mm=float(distance[near][hit]),
                too_deep=int((depth < -DEPTH_MM).sum()))


def playback(meta, keys):
    """Keep the delivered warning and distinguish the target from a possible source fit."""
    report = meta["playback"]
    need(report["fit_id"] == meta["id"] and report["basis_sha256"] == meta["shapeBasis"]
         and report["model"] == meta["model"], "playback target does not match the head")
    need(report["fps"] == 30 and report["duration_s"] == 2.4 and report["samples"] == keys,
         "playback clock does not match the turn")
    return dict(playback=report, note=meta.get("note"))


def inspect(path, blob, dense=False):
    m = Export(path, shared_meshes=("face", "pinna_L", "pinna_R"), blob=blob)
    doc = m.doc
    need(len(doc.get("animations", [])) == 1 and len(m.times) == 73
         and np.array_equal(m.times, (np.arange(73)/30).astype(np.float32)), "expected the 30 Hz turn")
    need(not m.targets and "brows" not in [d["name"] for d in doc["meshes"]], "use the plain head turn")
    meta = doc["asset"]["extras"]
    provenance = playback(meta, len(m.times))
    style = meta["hair"]
    need(style in ("crop", "coils", "bob", "ponytail"), "missing or unsupported scalp hair")
    by_name = {m.nodes[i]["name"]: i for i in m.joints}
    head, neck = by_name["head"], by_name["neck03"]
    node, = [n for n in m.nodes if "mesh" in n and doc["meshes"][n["mesh"]]["name"] == "hair"]
    draw, = doc["meshes"][node["mesh"]]["primitives"]
    need(not draw.get("targets"), "unexpected hair morph")
    skin = doc["skins"][node["skin"]]
    bind, links = palette(m, skin, head)
    need(bool(links) == (style in SWING_MM), "wrong hair rig for style")
    attr = draw["attributes"]
    check_weight_format(attr, doc["accessors"])
    points, joints, raw = (m.read(attr[k]) for k in ("POSITION", "JOINTS_0", "WEIGHTS_0"))
    need(raw.dtype == np.uint16 and joints.dtype == np.uint8 and joints.shape == raw.shape == (len(points), 4)
         and (raw.sum(1) == 65535).all(), "invalid hair weights")
    need(not joints[raw == 0].any(), "nonzero hair joint in an unused slot")
    indices = m.read(draw["indices"])
    first, stop = scalp(indices, len(points), draw["extras"]["brows"])
    quads = indices.astype(np.int64).reshape(-1, 6)
    quads = quads[quads[:, 0] < stop]
    ears = ear_indices(m)
    points, joints, weights = points[:stop], joints[:stop], raw[:stop] / 65535.
    base = len(m.joints)
    need(set(np.unique(joints[weights > 0])) <= {head, neck, *range(base, len(bind))}, "invalid hair joint")
    tie = tail = None
    if style == "ponytail":
        hinge, = [node for node, parent, _, _ in links if parent == head]
        tie = np.linalg.inv(bind[skin["joints"].index(hinge)])[:3, 3] * 1000
        tail = tail_starts(first, stop, joints, base, extras=draw["extras"])
    roots = roots_at_rest(points*1000, first, m.vertices*1000, m.normals, tie, tail)
    profile = strand_profile(points*1000, first, tail, tie)
    profile["pinnae"] = crossings(points*1000, quads, first, {k: m.vertices[f]*1000 for k, f in ears.items()})
    widths = length(points[first] - points[first+1])*1000
    need((widths > 0).all(), "collapsed root")
    profile["taper"] = ribbon_taper(points, first)
    profile["turns"] = ribbon_turns(points, first, tail)
    profile["binding"] = paired_binding(joints, raw[:stop])
    take = np.arange(0, stop, 1 if dense else 5)
    swing = (joints[take] >= base).any(1)
    rows = []
    # Check both holds, even when the measured keys skip the start of a hold.
    for key, angle in [(0, 0.), (15, 60.), (30, 60.), (54, -60.), (72, -60.)]:
        forward = (m.transforms(key, 0.)[head] @ m.binds[head])[:3, 2]
        need(abs(np.degrees(np.arctan2(forward[0], forward[2])) - angle) < .001,
             f"missing head turn at key {key}")
    for i in range(0, len(m.times), 1 if dense else 6):
        world = frame(m.transforms(i, 0.), links, skin["joints"], i)
        # Cancel the head's own motion before measuring swing from bind.
        rest = np.linalg.inv(world[head] @ bind[head])
        movement = rest @ world @ bind
        face = pose(m.vertices, m.indices, m.weights, movement[:base])
        normals = pose(m.normals, m.indices, m.weights, movement[:base], normals=True)
        hair = pose(points[take], joints[take], weights[take], movement)
        level = (rest @ world[neck])[1, 3]
        row = clearance(hair*1000, face*1000, normals, level*1000)
        row["point"] = int(take[row["point"]])
        if dense:
            row["turns"] = ribbon_turns(hair, first, tail)
            row["pinnae"] = crossings(hair*1000, quads, first, {k: face[f]*1000 for k, f in ears.items()})
        travel = length(hair[swing] - points[take[swing]])
        rows.append(dict(key=i, time_s=float(m.times[i]), swing_mm=float(travel.max(initial=0)*1000), **row))
    furthest = max(r["swing_mm"] for r in rows)
    minimum = SWING_MM.get(style)
    passed = roots["passed"] and (minimum is None or furthest > minimum) and not any(r["too_deep"] for r in rows)
    passed &= not any(side["crossing_pairs"] for r in [profile, *rows] for side in r.get("pinnae", {}).values())
    passed &= profile["taper"]["inverted_strips"] == 0
    passed &= profile["binding"]["split_rows"] == 0
    passed &= not any(group["first_bad_pair"] for r in [profile, *rows] for group in r.get("turns", {}).values())
    passed &= not any(profile[k]["over_32_mm"] for k in ("rooted", "tail") if k in profile)
    return dict(**provenance, fit=meta["id"], model=meta["model"], portrait=meta["portrait"], style=style,
                loose_joints=len(links), vertices=stop, width_quartiles_mm=np.percentile(widths, [25, 50, 75]).tolist(),
                groom=draw["extras"].get("groom"), ribbon_faces=2*len(quads), rest=profile, attachment=roots,
                swing_mm=furthest, required_over_mm=minimum, rows=rows, passed=passed)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("files", nargs="+", type=Path)
    parser.add_argument("--dense", action="store_true", help="read all keys and vertices")
    args = parser.parse_args()
    if not __debug__:
        parser.error("enable assertions for the GLB reader")
    failed = False
    for path in args.files:
        start = monotonic()
        record = dict(file=str(path), dense=args.dense, frame="glTF Y-up in the head's bind frame",
                      reach_mm=REACH_MM, depth_limit_mm=DEPTH_MM)
        try:
            blob = path.read_bytes()
            record["sha256"] = sha256(blob).hexdigest()
            record.update(inspect(path, blob, args.dense))
        except Exception as exc:
            record.update(passed=False, error=str(exc) or type(exc).__name__)
        failed |= not record["passed"]
        print(json.dumps(dict(**record, seconds=monotonic()-start), allow_nan=False), flush=True)
    return int(failed)


if __name__ == "__main__":
    sys.exit(main())
