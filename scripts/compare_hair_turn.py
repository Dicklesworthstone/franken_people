"""Compare the motion controls of two plain hair turns on the same fitted head.

python3 -B scripts/compare_hair_turn.py before.glb after.glb

Check exact exported values. A strand edit can change the links that carry the hair
or the turns of those links, even if each file passes check_hair_turn.py separately.
The comparison allows the rendered positions, normals and colours to change.
"""
import argparse
import json
from pathlib import Path
import sys

import numpy as np

from check_hair_turn import SWING_MM, frame, length, need, paired_binding, playback, pose
from check_hairline import Groom


def describe(g):
    m = g.model
    need(len(m.doc.get("animations", [])) == 1 and not m.targets
         and np.array_equal(m.times, (np.arange(73) / 30).astype(np.float32)),
         "expected a single plain 30 Hz turn")
    need(len(m.doc["animations"][0]["channels"]) == len(m.channels),
         "unexpected animation channel")
    need(g.style in ("bob", "ponytail", "crop", "coils") and bool(g.links) == (g.style in SWING_MM),
         "wrong hair rig for style")
    need(all(np.isfinite(v).all() for v in (g.bind, *m.channels.values(), g.data["POSITION"])),
         "non-finite motion or hair")
    ids, weights = g.data["JOINTS_0"][:g.stop], g.data["WEIGHTS_0"][:g.stop]
    need(ids.max() < len(g.bind) and (weights.sum(1) == 65535).all() and not ids[weights == 0].any(),
         "invalid scalp binding")
    neck, = [i for i in m.joints if m.nodes[i]["name"] == "neck03"]
    allowed = {g.head, neck, *range(len(m.joints), len(g.bind))}
    need(set(np.unique(ids[weights > 0])) <= allowed, "unexpected scalp joint")
    need(paired_binding(ids, weights)["split_rows"] == 0, "split joint weights on one row")
    return dict(fit=g.meta["id"], model=g.meta["model"], portrait=g.meta["portrait"],
                style=g.style, strips=len(g.first), vertices=g.stop, links=len(g.links),
                chains=sum(parent == g.head for _, parent, _, _ in g.links),
                **playback(g.meta, len(m.times)))


def body(g):
    # A new chain adds a child to the head. Compare the underlying skeleton
    # independently so a lost chain is reported in the hair section.
    nodes = []
    for i in g.model.joints:
        node = dict(g.model.nodes[i])
        if i == g.head:
            roots = {j for j, parent, _, _ in g.links if parent == i}
            node["children"] = [j for j in node.get("children", []) if j not in roots]
        nodes.append(node)
    return nodes


def same_body(a, b):
    a.same_fit(b)
    x, y = a.model, b.model
    need(a.style == b.style, "different cuts")
    need(a.head == b.head and x.joints == y.joints and body(a) == body(b)
         and np.array_equal(x.binds, y.binds) and np.array_equal(x.indices, y.indices)
         and np.array_equal(x.weights, y.weights), "different body binding")
    need(a.meta["playback"] == b.meta["playback"] and np.array_equal(x.times, y.times),
         "different playback")
    for m, g in ((x, a), (y, b)):
        links = {j for j, _, _, _ in g.links}
        need(all(i in m.joints or (i in links and key == "rotation") for i, key in m.channels),
             "unexpected animation channel")
    keys = {k for k in x.channels if k[0] in x.joints}
    other = {k for k in y.channels if k[0] in y.joints}
    need(keys == other and all(np.array_equal(x.channels[k], y.channels[k]) for k in keys),
         "different body motion")


def link_layout(g):
    return [(j, g.model.nodes[j]["name"], parent) for j, parent, _, _ in g.links]


def tip_shift(a, b):
    """Apply both sets of rotations to the candidate tips at the same stored keys."""
    base = len(b.model.joints)
    indices = b.data["JOINTS_0"]
    # Two edges per row. Exclude the fixed band and scalp-only tips.
    last = np.r_[b.first[1:], b.stop] - 2
    strips = np.flatnonzero((indices[last] >= base).any(1))
    need(len(strips), "moving links carry no tips")
    take = (last[strips, None] + [0, 1]).ravel()
    points = b.data["POSITION"][take]
    shares = b.data["WEIGHTS_0"][take] / 65535.
    joints = indices[take]

    def tips(world, links, key):
        matrices = frame(world, links, b.skin["joints"], key) @ b.bind
        edges = pose(points, joints, shares, matrices)
        return (edges[::2] + edges[1::2]) * 500.

    best = None
    for i, seconds in enumerate(b.model.times):
        world = b.model.transforms(i, 0.)
        travel = length(tips(world, a.links, i) - tips(world, b.links, i))
        j = int(travel.argmax())
        if best is None or travel[j] > best["max_mm"]:
            best = dict(key=i, time_s=float(seconds), strip=int(strips[j]), max_mm=float(travel[j]))
    return dict(tips=len(strips), keys=len(b.model.times), **best)


def compare(a, b):
    before, after = describe(a), describe(b)
    same_body(a, b)
    # An ordinal can be reused after removing a chain. Never pair tips or
    # attribute a shift to rotations across a change in the rig or binding.
    # scalp() already checked every index against the six indices per quad.
    topology = a.stop == b.stop and np.array_equal(a.first, b.first)
    positions = None
    if topology:
        distance = length(a.data["POSITION"][:a.stop] - b.data["POSITION"][:b.stop])
        positions = dict(changed=int(np.count_nonzero(distance)), max_mm=float(distance.max() * 1000.))
    layout = link_layout(a) == link_layout(b) and a.skin["joints"] == b.skin["joints"]
    checks = dict(topology=topology, links=layout)
    links = list(zip(a.links, b.links, strict=True)) if layout else []
    if layout:
        checks["bind"] = np.array_equal(a.bind, b.bind) and all(x[2] == y[2] for x, y in links)
    if topology and layout:
        for name in ("JOINTS_0", "WEIGHTS_0"):
            checks[name] = np.array_equal(a.data[name][:a.stop], b.data[name][:b.stop])
    changed = shift = None
    if all(checks.values()):
        changed = []
        for (node, _, _, old), (_, _, _, new) in links:
            keys = np.flatnonzero((old != new).any(1))
            if len(keys):
                changed.append(dict(node=node, name=a.model.nodes[node]["name"],
                                    count=len(keys), first_key=int(keys[0])))
        checks["rotations"] = not changed
        if changed:
            shift = tip_shift(a, b)
    return dict(before=before, after=after, checks=checks, changed_links=changed,
                rest_positions=positions, tip_shift=shift, frame="glTF world, Y up", passed=all(checks.values()))


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("before", type=Path)
    parser.add_argument("after", type=Path)
    args = parser.parse_args()
    if not __debug__:
        parser.error("enable assertions for the GLB reader")
    result = dict(paths=[str(args.before), str(args.after)])
    try:
        a = Groom(args.before)
        result["before_sha256"] = a.sha
        b = Groom(args.after)
        result["after_sha256"] = b.sha
        result.update(compare(a, b))
    except Exception as exc:
        result.update(passed=False, error=str(exc) or type(exc).__name__)
    result["exit_status"] = int(not result["passed"])
    print(json.dumps(result, allow_nan=False))
    return result["exit_status"]


if __name__ == "__main__":
    sys.exit(main())
