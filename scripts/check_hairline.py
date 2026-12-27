"""Read the nape on a fitted GLB in millimetres. See study_hair.py for input selection.

The crop has short locks with the same number of stations as the fine edge.
Find that edge independently on a second cut of the same fit, where it has
its own station count. Identify the actual strips by comparing root positions.
"""
from hashlib import sha256

import numpy as np
from scipy.optimize import least_squares

from check_hair_turn import Export, check_weight_format, frame, length, need, palette, playback, pose, scalp, tail_starts


def instant(times, seconds):
    """Locate the camera time on the actual glTF clock, including its rounded f32 keys."""
    times = np.asarray(times, dtype=float)
    need(len(times) and np.isfinite(times).all() and (np.diff(times) > 0).all(), "invalid turn clock")
    need(times[0] <= seconds <= times[-1], "frame outside the turn")
    left = int(np.searchsorted(times, seconds, side="right")) - 1
    if times[left] == seconds:
        return left, 0.
    return left, float((seconds-times[left]) / (times[left+1]-times[left]))


def check_hair_attributes(attr, accessors):
    """The study reads the native integer fields before glTF normalisation."""
    check_weight_format(attr, accessors)
    for name, kind, width, normalised in (
        ("POSITION", 5126, "VEC3", False), ("NORMAL", 5126, "VEC3", False),
        ("JOINTS_0", 5121, "VEC4", False), ("WEIGHTS_0", 5123, "VEC4", True),
        ("COLOR_0", 5123, "VEC4", True),
    ):
        need(name in attr, f"missing hair {name}")
        field = accessors[attr[name]]
        need(field["componentType"] == kind and field["type"] == width
             and field.get("normalized", False) is normalised
             and field["count"] == accessors[attr["POSITION"]]["count"], f"invalid hair {name}")


def changed_strips(first, stop, base, other):
    """Count RGB changes before the brows. Opacity and shading normals stay fixed."""
    for name in ("POSITION", "NORMAL", "JOINTS_0", "WEIGHTS_0"):
        need(np.array_equal(base[name], other[name]), f"different hair {name}")
    before, after = base["COLOR_0"], other["COLOR_0"]
    need((before[:, 3] == 65535).all() and (after[:, 3] == 65535).all(), "expected opaque hair")
    changed = (before[:stop, :3] != after[:stop, :3]).any(1)
    altered = np.logical_or.reduceat(changed, first)
    need(altered.any(), "no scalp colour changed")
    return int(altered.sum())


def check_tint(points, face, left, right):
    """The ears draw copies of the scalp edge. Atlas cuts also repeat points."""
    colour = np.concatenate((face, left, right))
    need(colour.shape == points.shape and np.isfinite(colour).all(), "invalid skin tint")
    need(np.isfinite(points).all(), "invalid skin point")
    xyz, first, inverse = np.unique(points, axis=0, return_index=True, return_inverse=True)
    same = first[inverse.ravel()]
    need(np.array_equal(colour, colour[same]), "different skin tint at a shared point")
    start = len(face)
    for name, ear in (("pinna_L", left), ("pinna_R", right)):
        need((same[start:start+len(ear)] < len(face)).any(), f"no face join at {name}")
        start += len(ear)
    return xyz, colour[first]


def skin_tint(model):
    """Read RGB in the same order as Export's three skin sections."""
    def read(name):
        mesh, = (m for m in model.doc["meshes"] if m["name"] == name)
        draw, = mesh["primitives"]
        attr = draw["attributes"]
        fields = model.doc["accessors"]
        need("COLOR_0" in attr, f"missing {name} tint")
        field = fields[attr["COLOR_0"]]
        need(field["componentType"] == 5126 and field["type"] == "VEC3"
             and not field.get("normalized") and field["count"] == fields[attr["POSITION"]]["count"],
             f"invalid {name} tint")
        return model.read(attr["COLOR_0"])

    def section(name):
        # A portrait with expressions splits the moving skin from its neighbours.
        pieces = [read(name)] + [read(m["name"]) for m in model.doc["meshes"]
                                 if m["name"].startswith(name + "_moving")]
        return np.concatenate(pieces) if len(pieces) > 1 else pieces[0]

    return check_tint(model.vertices, section("face"), section("pinna_L"), section("pinna_R"))


def crop_strips(first, stop):
    """Join strips for the still, repeating one index on each side of each join."""
    repeats = np.ones(stop, dtype=np.int64)
    repeats[first[1:]-1] += 1
    repeats[first[1:]] += 1
    return np.repeat(np.arange(stop), repeats)


def compare_crop(turn, still):
    """Compare *base* attributes before expression shapes, posing and the turn."""
    doc = still.doc
    meta = doc["asset"]["extras"]
    a = turn.model
    need(not doc.get("animations") and not a.targets and len(a.doc.get("animations", [])) == 1
         and np.array_equal(a.times, (np.arange(73)/30).astype(np.float32)), "expected a plain turn and a still")
    playback(turn.meta, len(a.times))
    need(meta["hair"] == turn.style == "crop"
         and meta["appearance"]["tone"] == turn.meta["appearance"]["tone"], "different crop or tone")
    for field in ("id", "model", "shapeBasis", "portrait", "source"):
        need(meta[field] == turn.meta[field], f"different {field}")
    need(len(a.doc["skins"]) == len(doc["skins"]) == 1 and a.joints == still.joints
         and a.parents == still.parents and np.array_equal(a.binds, still.binds)
         and all(a.nodes[i]["name"] == still.nodes[i]["name"] for i in a.joints),
         "different crop binding")
    xyz, colour = skin_tint(still)
    need(np.array_equal(turn.tint[0], xyz), "different skin points")
    need(np.array_equal(turn.tint[1], colour), "different skin tint between exports")

    meshes = {m["name"]: m for m in doc["meshes"]}
    cap, = meshes["hair"]["primitives"]
    brow, = meshes["brows"]["primitives"]
    need(cap.get("mode") == 5 and not cap.get("targets") and cap["extras"]["brows"] == 0
         and brow.get("mode", 4) == 4 and brow["extras"]["brows"] == turn.extras["brows"],
         "expected separate crop strips and brow triangles")
    need(np.array_equal(still.read(cap["indices"]).ravel(), crop_strips(turn.first, turn.stop)),
         "different crop strips")
    eyes = still.read(brow["indices"]).astype(np.int64).ravel()
    # The turn lists two triangles per quad. No triangles span successive strips.
    offset = 3 * (turn.stop - 2*len(turn.first))
    need(np.array_equal(turn.indices.ravel()[offset:], eyes + turn.stop), "different brow triangles")
    for draw, part, section in ((cap, "crop", slice(turn.stop)), (brow, "brows", slice(turn.stop, None))):
        attr = draw["attributes"]
        check_hair_attributes(attr, doc["accessors"])
        need(attr.keys() == turn.data.keys(), f"different {part} fields")
        for key, values in turn.data.items():
            need(np.array_equal(still.read(attr[key]), values[section]), f"different {part} {key}")
    return dict(still_sha256=sha256(still.blob).hexdigest(), turn_sha256=turn.sha, skin_points=len(xyz),
                scalp_vertices=turn.stop, strips=len(turn.first),
                brow_and_lash_vertices=len(turn.data["POSITION"])-turn.stop)


class Groom:
    """One of the plain head turns accepted by check_hair_turn."""

    def __init__(self, path):
        model = Export(path, shared_meshes=("face", "pinna_L", "pinna_R"))
        doc = model.doc
        self.tint = skin_tint(model)
        self.model = model
        self.meta = doc["asset"]["extras"]
        self.sha = sha256(model.blob).hexdigest()
        self.style = self.meta["hair"]
        self.head, = (i for i in model.joints if model.nodes[i]["name"] == "head")
        self.origin = np.linalg.inv(model.binds[self.head])[:3, 3] * 1000
        hair, = [m for m in doc["meshes"] if m["name"] == "hair"]
        prim, = hair["primitives"]
        need(prim.get("mode", 4) == 4 and not prim.get("targets"), "expected plain hair triangles")
        self.extras = prim["extras"]
        check_hair_attributes(prim["attributes"], doc["accessors"])
        self.data = {k: model.read(i) for k, i in prim["attributes"].items()}
        self.indices = model.read(prim["indices"])
        points = self.data["POSITION"]
        self.first, self.stop = scalp(self.indices, len(points), prim["extras"]["brows"])
        self.stations = np.diff(np.r_[self.first, self.stop]) // 2
        self.start = (points[self.first] + points[self.first + 1]) * 500 - self.origin
        self.width = length(points[:self.stop:2] - points[1:self.stop:2]) * 1000
        self.skin = doc["skins"][-1]
        self.bind, self.links = palette(model, self.skin, self.head)

    def same_fit(self, other):
        for field in ("id", "model", "shapeBasis", "portrait"):
            need(self.meta[field] == other.meta[field], f"different {field}")
        need(np.array_equal(self.model.vertices, other.model.vertices)
             and np.array_equal(self.model.faces, other.model.faces)
             and np.array_equal(self.origin, other.origin), "different head surface")

    def pigment(self, other):
        """Control colour at fixed age. An age change may also change the hairline."""
        self.same_fit(other)
        need(self.style == other.style and self.meta["appearance"]["tone"] != other.meta["appearance"]["tone"],
             "expected two tones on the same style")
        need(np.array_equal(self.first, other.first) and self.stop == other.stop
             and np.array_equal(self.indices, other.indices), "different hair topology")
        error = float(np.max(np.abs(self.width - other.width)))
        need(error == 0., f"width changed by {error} mm")
        altered = changed_strips(self.first, self.stop, self.data, other.data)
        # A channel supplies only its own property. For example, the
        # head turn uses the exported joint's translation at every key.
        a, b = self.model, other.model
        joints = self.skin["joints"]
        need(len(a.doc.get("animations", [])) == len(b.doc.get("animations", [])) == 1,
             "expected a single turn in each export")
        need(joints == other.skin["joints"] and np.array_equal(self.bind, other.bind)
             and all(a.nodes[i] == b.nodes[i] for i in joints), "different joint frame or hierarchy")
        need(np.array_equal(a.indices, b.indices) and np.array_equal(a.weights, b.weights),
             "different head binding")
        need(np.array_equal(a.times, b.times) and a.channels.keys() == b.channels.keys()
             and all(np.array_equal(v, b.channels[k]) for k, v in a.channels.items()),
             "different motion")
        return dict(stations=len(self.width), strips=len(self.first), changed_strips=altered,
                    max_width_error_mm=error, comparison_sha256=other.sha)

    def nape(self, coils):
        self.same_fit(coils)
        need(coils.style == "coils", "need a coils reference")
        fringe = coils.start[coils.stations == 5]
        n = len(fringe)
        need(0 < n < len(self.first) and np.array_equal(fringe, coils.start[-n:])
             and (self.stations[-n:] == 5).all(), "no separate fine edge")
        error = float(length(fringe - self.start[-n:]).max())
        need(error < .001, f"edge roots differ by {error} mm")
        x, y, z = self.start.T
        selected = (np.abs(x) <= 30) & (z < -15)
        if self.style == "ponytail":
            selected &= ~tail_starts(self.first, self.stop, self.data["JOINTS_0"], len(self.model.joints),
                                     extras=self.extras)
        grid = np.arange(-42., 41., 2.)
        area = band_areas(self.model.vertices * 1000 - self.origin, self.model.faces, grid)
        need((area > 0).all(), "nape band without skin")
        total = np.histogram(y[selected], grid)[0]
        fine = np.histogram(y[-n:][selected[-n:]], grid)[0]
        widths = np.histogram(y[selected], grid, weights=self.width[self.first[selected] // 2])[0]
        main = total - fine
        need(main.sum() and fine.sum() and (main >= 0).all(), "missing main or fine roots")
        return dict(origin_mm=self.origin.tolist(), bounds_mm=grid.tolist(), area_mm2=area.tolist(),
                    main=main.tolist(), fine=fine.tolist(), all=total.tolist(), root_width_sum_mm=widths.tolist(),
                    main_transition=transition(main, area, grid), combined_transition=transition(total, area, grid),
                    fringe_sha256=coils.sha, shared_fringe_strips=n, shared_root_error_mm=error)

    def at_start(self):
        """Return skin and scalp surfaces in the first exported key for the static camera checks."""
        return self.at_time(0.)[0]

    def at_time(self, seconds):
        """Skin the head and scalp at one exposure, retaining the interpolation interval."""
        m = self.model
        need(not m.targets and m.times[0] == 0, "expected a plain turn from rest")
        left, fraction = instant(m.times, seconds)
        body = m.transforms(left, fraction)
        world = frame(body, self.links, self.skin["joints"], left, fraction)
        matrices = world @ self.bind
        face = pose(m.vertices, m.indices, m.weights, matrices[:len(m.joints)])
        hair = pose(self.data["POSITION"][:self.stop], self.data["JOINTS_0"][:self.stop],
                    self.data["WEIGHTS_0"][:self.stop] / 65535., matrices)
        ribbons = self.indices.reshape(-1, 3)
        scalp_faces = ribbons[ribbons[:, 0] < self.stop]
        need(scalp_faces.max() < self.stop, "ribbon crosses into brows")
        # Each pair of successive stations supplies a quad, two triangles.
        strips = np.repeat(np.arange(len(self.first)), 2 * (self.stations - 1))
        surfaces = (face, m.faces), (hair, scalp_faces), strips
        return surfaces, dict(left_key=left, left_s=float(m.times[left]), fraction=fraction)


def clip(poly, axis, value, sign):
    """Clip a convex polygon against one plane without snapping its vertices."""
    if not poly:
        return []
    result = []
    last = poly[-1]
    inside = sign * (last[axis] - value) >= 0
    for point in poly:
        now = sign * (point[axis] - value) >= 0
        if inside != now:
            t = (value - last[axis]) / (point[axis] - last[axis])
            result.append(last + (point - last) * t)
        if now:
            result.append(point)
        last, inside = point, now
    return result


def band_areas(points, faces, grid):
    """Area of the rear 60 mm strip in each height band. glTF has Y up and the back at negative Z."""
    tri = points[faces]
    lo, hi = tri.min(1), tri.max(1)
    use = ((hi[:, 0] >= -30) & (lo[:, 0] <= 30) & (lo[:, 1] <= grid[-1])
           & (hi[:, 1] >= grid[0]) & (lo[:, 2] < -15))
    pieces = []
    for face in tri[use]:
        poly = clip(clip(clip(list(face), 2, -15, -1), 0, -30, 1), 0, 30, -1)
        pieces.extend([poly[0], poly[i], poly[i+1]] for i in range(1, len(poly)-1))
    need(pieces, "no skin behind the head")
    p = np.asarray(pieces)
    area = length(np.cross(p[:, 1]-p[:, 0], p[:, 2]-p[:, 0])) / 2
    a, b, c = np.sort(p[:, :, 1], axis=1).T

    def below(y):
        # A triangle cut from the lower corner has the full area times
        # the two edge fractions. Above b, remove the upper corner instead.
        ratio = np.zeros(len(a))
        ratio[y >= c] = 1
        i = (a < y) & (y < b)
        ratio[i] = (y-a[i])**2 / ((b[i]-a[i]) * (c[i]-a[i]))
        i = (b <= y) & (y < c)
        ratio[i] = 1 - (c[i]-y)**2 / ((c[i]-b[i]) * (c[i]-a[i]))
        return ratio @ area

    return np.diff([below(y) for y in grid])


def transition(counts, area, grid):
    """Fit a rising cubic to root density. Keep measured peaks even if the curve misses them."""
    level = counts[-10:].sum() / area[-10:].sum()
    need(level > 0, "no roots in upper bands")
    y = (grid[:-1] + grid[1:]) / 2
    density = counts / area

    def residual(x):
        start, span, top = x
        t = np.clip((y-start) / span, 0, 1)
        return (top * t*t*(3-2*t) - density) * np.sqrt(area)

    trials = [least_squares(residual, [-10-span/2, span, level], bounds=([-42, .5, 0], [10, 52, 10]))
              for span in (4, 14, 22, 35)]
    result = dict(peak_per_mm2=float(density.max()), peak_at_mm=float(y[density.argmax()]),
                  upper_mean_per_mm2=float(level))
    # A spike of fine roots need not have a monotone transition at all.
    # Keep its counts. An unconverged estimate is not a measured width.
    best = min(trials, key=lambda r: r.cost)
    if not best.success or not np.isfinite(best.x).all():
        return dict(**result, converged=False, span_mm=None, under_15_mm=None)
    # A constrained solution can converge even when the rise extends past
    # the search window. A flat profile cannot locate both ends either.
    start, span, top = map(float, best.x)
    names = ("start_mm", "span_mm", "plateau_per_mm2")
    limits = {k: float(v) for k, v, active in zip(names, best.x, best.active_mask, strict=True) if active}
    rank = int(np.linalg.matrix_rank(best.jac))
    resolved = not limits and rank == len(names)
    return dict(**result, converged=True, active_bounds=limits, fit_rank=rank,
                start_mm=start, span_mm=span if resolved else None, plateau_per_mm2=top,
                under_15_mm=span < 15. if resolved else None,
                rms_per_mm2=float(length(best.fun) / np.sqrt(area.sum())))
