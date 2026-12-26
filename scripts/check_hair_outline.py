"""Find straight spans on the *outer* silhouette at a recorded head camera.

Read the triangles before shading. A long span is a place to look on the
matched photograph. It could be a single stray hair, a shallow curve below
pixel resolution, or several small strands. This does not find interior edges.
"""
from bisect import bisect_right
from fractions import Fraction
from functools import cache
from itertools import pairwise
from math import radians, tan
from typing import NamedTuple

import numpy as np

from check_hair_turn import length, need


def project(points, optics, width, height):
    pos = np.asarray(optics["position"])
    look = np.asarray(optics["focus"]) - pos
    need(optics["roll"] == 0 and length(look) > 0 and 0 < optics["fov"] < 180, "invalid camera")
    forward = look / length(look)
    across = np.cross(forward, [0., 1., 0.])
    need(length(across) > 0, "camera points along the up axis")
    right = across / length(across)
    up = np.cross(right, forward)
    step = 2 * tan(radians(optics["fov"] / 2)) / height
    delta = points - pos
    depth = delta @ forward
    need((depth > 0).all(), "head behind the camera")
    x = width / 2 + (delta @ right) / depth / step
    y = height / 2 - (delta @ up) / depth / step
    need(np.isfinite(x).all() and np.isfinite(y).all(), "invalid projection")
    return np.column_stack((x, y, 1 / depth)), step


def _boundary(vertices, triangles, axis, size):
    """Keep every triangle that can reach either extreme of a scan line."""
    x, y = vertices[:, axis], vertices[:, 1-axis]
    a, b, c = triangles.T
    start = np.minimum(np.minimum(x[a], x[b]), x[c])
    stop = np.maximum(np.maximum(x[a], x[b]), x[c])
    first = np.clip(np.ceil(start-.5), 0, size).astype(int)
    end = np.clip(np.ceil(stop-.5), 0, size).astype(int)
    active = np.flatnonzero(end > first)
    if not len(active):
        return active
    first, end = first[active], end[active]
    a, b, c = triangles[active].T
    low = np.minimum(np.minimum(y[a], y[b]), y[c])
    high = np.maximum(np.maximum(y[a], y[b]), y[c])
    # Round outwards for this rejection only. Intersect the retained
    # edges below with the original vertices and keep every tie.
    guard = 1.e-10 * np.maximum(1., np.maximum(abs(low), abs(high)))
    low, high = low-guard, high+guard

    # The first scan through each triangle must encounter an edge
    # somewhere in [low, high]. Thus the minimum on that scan is at
    # most high and the maximum at least low. No witness means no cut.
    levels = int(size).bit_length()
    upper = np.full((levels, size), np.inf)
    lower = np.full((levels, size), -np.inf)
    np.minimum.at(upper[0], first, high)
    np.maximum.at(lower[0], first, low)

    # Discard only if strictly inside at *every* scan it spans. Row i
    # stores the weakest bounds across 2**i consecutive scans. Two
    # overlapping blocks cover any range, including its last scan.
    for i in range(1, levels):
        half = 1 << (i-1)
        upper[i, :-half] = np.maximum(upper[i-1, :-half], upper[i-1, half:])
        lower[i, :-half] = np.minimum(lower[i-1, :-half], lower[i-1, half:])
    row = np.searchsorted(1 << np.arange(levels), end-first, side="right") - 1
    last = end - (1 << row)
    near_low = low <= np.maximum(upper[row, first], upper[row, last])
    near_high = high >= np.minimum(lower[row, first], lower[row, last])
    return active[near_low | near_high]


def edges(vertices, triangles, axis, size, strips=None):
    """Intersect projected edges at pixel centres. At equal extent prefer the nearer strip."""
    limits = np.full((2, size), np.inf)
    inverse = np.zeros_like(limits)
    unseen = len(triangles)
    owners = np.full((2, size), unseen, dtype=np.int64)
    if strips is not None:
        need(len(strips) == len(triangles) and strips.min() >= 0 and strips.max() < unseen,
             "invalid strip indices")
    if vertices.dtype == np.float64:
        keep = _boundary(vertices, triangles, axis, size)
        triangles = triangles[keep]
        if strips is not None:
            strips = strips[keep]
    order = [axis, 1-axis, 2]
    # Only one direction of a non-horizontal edge is needed. Order it
    # along the scan axis and use a half-open interval at shared ends.
    for start in range(0, len(triangles), 32768):
        t = triangles[start:start+32768]
        a, b = t.ravel(), t[:, [1, 2, 0]].ravel()
        swap = vertices[a, axis] > vertices[b, axis]
        p = vertices[np.where(swap, b, a)][:, order]
        q = vertices[np.where(swap, a, b)][:, order]
        first = np.clip(np.ceil(p[:, 0]-.5), 0, size).astype(int)
        count = np.clip(np.ceil(q[:, 0]-.5), 0, size).astype(int) - first
        if not count.any():
            continue
        i = np.repeat(np.arange(len(p)), count)
        scan = np.arange(len(i)) + (first + count - count.cumsum())[i]
        fraction = (scan+.5-p[i, 0]) / (q[i, 0]-p[i, 0])
        value = p[i, 1] + fraction * (q[i, 1]-p[i, 1])
        depth = p[i, 2] + fraction * (q[i, 2]-p[i, 2])
        for k, candidate in enumerate((value, -value)):
            previous = limits[k].copy()
            np.minimum.at(limits[k], scan, candidate)
            changed = limits[k] < previous
            earlier = inverse[k].copy()
            inverse[k, changed] = 0
            take = candidate == limits[k, scan]
            np.maximum.at(inverse[k], scan[take], depth[take])
            if strips is not None:
                # Each triangle contributed three projected edges. If a
                # shared edge ties in depth too, keep the lower strip ID.
                owners[k, changed | (inverse[k] > earlier)] = unseen
                take &= depth == inverse[k, scan]
                np.minimum.at(owners[k], scan[take], strips[start + i[take]//3])
    owners[owners == unseen] = -1
    return limits, inverse, owners


def spans(position, inverse, visible, step, axis, owners=None, *, ranked=None):
    """Test all intermediate samples. Optionally collect multi-strip candidates over 10 mm."""
    best = None
    multiple = None
    if owners is not None:
        need(len(owners) == len(visible) and (owners[visible] >= 0).all(), "missing strip along the contour")
    runs = 0
    # Each orientation covers slopes up to one. A gap or a jump to
    # another contour ends the run. Never interpolate across hidden hair.
    adjacent = visible[1:] & visible[:-1]
    pairs = np.flatnonzero(adjacent)
    adjacent[pairs] &= np.abs(position[pairs+1] - position[pairs]) <= 1.
    for i in np.flatnonzero(adjacent).tolist():
        if i == 0 or not adjacent[i-1]:
            runs += 1
        end = i+1
        while end < len(adjacent) and adjacent[end]:
            end += 1
        if end-i < 2:
            continue
        # Intersection of all slope intervals keeps every point within
        # half a pixel in the sampled direction, without rounding pixels.
        delta = position[i+1:end+1] - position[i]
        steps = np.arange(1, len(delta)+1)
        lo = np.maximum.accumulate((delta-.5)/steps)
        hi = np.minimum.accumulate((delta+.5)/steps)
        slope = delta / steps
        fits = (lo <= slope) & (slope <= hi) & (steps >= 2)
        if not fits.any():
            continue
        # Use the closest depth in the run to express the projected
        # length conservatively in millimetres in a plane facing the camera.
        nearest = np.maximum.accumulate(inverse[i:end+1])[1:]
        sizes = np.where(fits, np.hypot(steps, delta)*step*1000/nearest, 0.)
        k = int(sizes.argmax())
        if best is None or sizes[k] > best[0]:
            best = (float(sizes[k]), i, i+k+1)
        # A longer single strand can hide a shorter span that crosses
        # strips. The first change counts even if the same strip returns.
        if owners is not None and (ranked is not None or multiple is None or sizes[k] > multiple[0]):
            changes = np.flatnonzero(owners[i+1:end+1] != owners[i])
            if len(changes):
                first = int(changes[0])
                if ranked is not None:
                    for index in np.flatnonzero(sizes[first:] > 10.):
                        candidate = first + int(index)
                        ranked.append((float(sizes[candidate]), i, i+candidate+1))
                k = first + int(sizes[first:].argmax())
                if sizes[k] > 0 and (multiple is None or sizes[k] > multiple[0]):
                    multiple = (float(sizes[k]), i, i+k+1)

    def witness(choice):
        return _witness(choice, position, inverse, axis, owners)

    return dict(visible=int(visible.sum()), runs=runs, longest=witness(best), longest_multiple=witness(multiple))


def _witness(choice, position, inverse, axis, owners):
    if choice is None:
        return None
    size, i, j = choice

    def xy(row):
        v = [float(row+.5), float(position[row])]
        return v if axis == 0 else v[::-1]

    delta = position[i+1:j+1] - position[i]
    error = np.abs(delta - (delta[-1]/(j-i)) * np.arange(1, j-i+1))
    row = dict(start_px=xy(i), end_px=xy(j), span_mm=size,
               nearest_depth_m=float(1/inverse[i:j+1].max()), samples=j-i+1, deviation_px=float(error.max()))
    if owners is not None:
        ids = owners[i:j+1]
        row.update(strip_ids=ids.tolist(), distinct_strips=len(np.unique(ids)),
                   strip_changes=int(np.count_nonzero(np.diff(ids))))
    return row


def _outer_faces(vertices, triangles, keep, axis, sign, a, b):
    """Discard faces proved interior over their entire overlap with the chord."""
    x = np.asarray(vertices[triangles[keep], axis], dtype=float)
    left = np.maximum(x.min(axis=1), float(a))
    right = np.minimum(x.max(axis=1), float(b))
    mask = left < right
    keep = keep[mask]
    if not len(keep):
        return keep
    heights = sign * np.asarray(vertices[triangles[keep], 1-axis], dtype=float)

    # Between consecutive projected endpoints every covering triangle
    # offers an edge at least as far out as its innermost vertex. Work
    # with the recorded coordinates, including subpixel intervals.
    bounds, indices = np.unique(np.r_[left[mask], right[mask]], return_inverse=True)
    start, stop = np.split(indices, 2)
    size = len(bounds) - 1
    levels = size.bit_length()
    row = np.searchsorted(1 << np.arange(levels), stop-start, side="right") - 1
    last = stop - (1 << row)
    # Two overlapping power-of-two blocks cover a triangle's range.
    # Pass each upper bound down to both halves until each elementary
    # interval has the tightest bound offered by any covering triangle.
    table = np.full((levels, size), np.inf)
    high = heights.max(axis=1)
    np.minimum.at(table, (row, start), high)
    np.minimum.at(table, (row, last), high)
    for level in range(levels-1, 0, -1):
        half = 1 << (level-1)
        parent, child = table[level], table[level-1]
        np.minimum(child, parent, out=child)
        np.minimum(child[half:], parent[:-half], out=child[half:])

    # Propagate the weakest bound back up. Keep all ties, since even
    # coincident edges may exchange depth order within the interval.
    for level in range(1, levels):
        half = 1 << (level-1)
        child = table[level-1]
        table[level, :-half] = np.maximum(child[:-half], child[half:])
    return keep[heights.min(axis=1) <= np.maximum(table[row, start], table[row, last])]


def _candidates(vertices, triangles, axis, sign, chord):
    """Keep faces that could reach the band or project farther out."""
    start, end = chord["start_px"], chord["end_px"]
    a, b = Fraction(start[axis]), Fraction(end[axis])
    y = sign * Fraction(start[1-axis])
    z = sign * Fraction(end[1-axis])
    slope = (z-y)/(b-a)
    half = Fraction(1, 2)
    # All rejection bounds round outwards. Do not reuse the scan-line
    # filter here. A triangle could fit entirely between two samples.
    limit = np.nextafter(float(max(y, z) + half), np.inf)
    near = sign * vertices[:, 1-axis] <= limit
    i, j, k = triangles.T
    keep = np.flatnonzero(near[i] | near[j] | near[k])
    keep = _outer_faces(vertices, triangles, keep, axis, sign, a, b)

    # Linear clipping is exact for the recorded, already projected doubles.
    points = {}
    for index in np.unique(triangles[keep]):
        x = Fraction(float(vertices[index, axis]))
        height = sign * Fraction(float(vertices[index, 1-axis]))
        points[index] = x, height - y - slope*(x-a)

    return a, b, keep, points


def _strip_intervals(vertices, triangles, axis, sign, chord):
    """Project each triangle clipped against the two sides of the chord band."""
    a, b, keep, points = _candidates(vertices, triangles, axis, sign, chord)
    half = Fraction(1, 2)

    def interval(triangle, level):
        # The projection of a clipped triangle is an interval. Its ends
        # come from surviving vertices and crossings of the clipping line.
        cuts = [x for x, h in triangle if h <= level]
        if not cuts:
            return None
        if len(cuts) < 3:
            for (x, h), (xx, hh) in zip(triangle, triangle[1:] + triangle[:1]):
                if h < level < hh or hh < level < h:
                    cuts.append(x + (xx-x)*(level-h)/(hh-h))
        left, right = max(a, min(cuts)), min(b, max(cuts))
        return (left, right) if left < right else None

    support, beyond = [], []
    for face in triangles[keep]:
        triangle = [points[i] for i in face]
        if piece := interval(triangle, half):
            support.append(piece)
        # Equality at half a pixel is allowed. The closure of a strict
        # cut has the same width if there is a point strictly outside.
        if any(h < -half for _, h in triangle) and (piece := interval(triangle, -half)):
            beyond.append(piece)
    return a, b, support, beyond


def _union(pieces):
    out = []
    for left, right in sorted(pieces):
        if not out or left > out[-1][1]:
            out.append((left, right))
        elif right > out[-1][1]:
            out[-1] = out[-1][0], right
    return out


def between_samples(vertices, triangles, axis, sign, chord):
    """Look for positive-width failures of a sampled outer chord.

    In the scan direction there must be hair at or before the inner
    boundary, and none farther out than the opposite boundary. A failure
    persists even if skin hides the hair. Meeting these necessary conditions
    alone says nothing about visibility, lock identity or continuity.
    """
    a, b, support, beyond = _strip_intervals(vertices, triangles, axis, sign, chord)
    gaps = []
    cursor = a
    for left, right in _union(support):
        if left > cursor:
            gaps.append((cursor, left))
        cursor = right
    if cursor < b:
        gaps.append((cursor, b))

    def describe(ranges):
        if not ranges:
            return None
        u, v = max(ranges, key=lambda r: r[1]-r[0])
        return dict(total_px=float(sum(t-s for s, t in ranges)), widest_px=float(v-u),
                    from_px=float(u), to_px=float(v))

    return dict(axis=axis, ruled_out=bool(gaps or beyond),
                no_support=describe(gaps), protruding=describe(_union(beyond)))


class _Edge(NamedTuple):
    """Over a projected edge, signed extent and reciprocal depth are affine."""
    slope: Fraction
    intercept: Fraction
    rate: Fraction
    inverse: Fraction
    strip: int | None

    def height(self, u):
        return self.slope*u + self.intercept

    def depth(self, u):
        return 1 / (self.rate*u + self.inverse)

    def order(self, u):
        # As on the sampled scan, skin owns an exact tie against hair.
        return self.height(u), self.strip is not None, self.depth(u), self.strip

    def crossing(self, other):
        if self.slope != other.slope:
            return (other.intercept-self.intercept) / (self.slope-other.slope)
        if self.intercept == other.intercept and self.rate != other.rate:
            return (other.inverse-self.inverse) / (self.rate-other.rate)
        return None


def _merge(left, right):
    """Merge two partial outer profiles, preserving breaks between strips."""
    bounds = sorted({u for parts in (left, right) for a, b, _ in parts for u in (a, b)})
    result = []

    def append(a, b, edge):
        if result and result[-1][1:] == (a, edge):
            result[-1] = result[-1][0], b, edge
        else:
            result.append((a, b, edge))

    i = j = 0
    for a, b in pairwise(bounds):
        while i < len(left) and left[i][1] <= a:
            i += 1
        while j < len(right) and right[j][1] <= a:
            j += 1
        p = left[i][2] if i < len(left) and left[i][0] <= a else None
        q = right[j][2] if j < len(right) and right[j][0] <= a else None
        if p is None or q is None:
            if p or q:
                append(a, b, p or q)
            continue
        at = p.crossing(q)
        cuts = (a, at, b) if at is not None and a < at < b else (a, b)
        for u, v in pairwise(cuts):
            mid = (u+v)/2
            append(u, v, p if p.order(mid) <= q.order(mid) else q)
    return result


def _profile(skin, hair, strips, axis, sign, chord):
    """Merge the outer edges of skin and hair. Gaps may remain."""
    profiles = []
    half = Fraction(1, 2)
    for (vertices, triangles), owners in ((skin, None), (hair, strips)):
        start, end, keep, points = _candidates(vertices, triangles, axis, sign, chord)
        seen = set()
        for index in keep:
            i, j, k = triangles[index]
            strip = None if owners is None else int(owners[index])
            for p, q in ((i, j), (j, k), (k, i)):
                if points[p][0] > points[q][0]:
                    p, q = q, p
                if (p, q, strip) in seen:
                    continue
                seen.add((p, q, strip))
                x, h = points[p]
                y, g = points[q]
                a, b = max(x, start), min(y, end)
                if a >= b or min(h, g) > half:
                    continue
                inv = Fraction(float(vertices[p, 2]))
                rate = (Fraction(float(vertices[q, 2]))-inv)/(y-x)
                slope = (g-h)/(y-x)
                edge = _Edge(slope, h-slope*x, rate, inv-rate*x, strip)
                if min(edge.height(a), edge.height(b)) <= half:
                    profiles.append([(a, b, edge)])
    # Only two winners can compete between consecutive breakpoints.
    # Merge pairs in balanced rounds to avoid intersecting every edge pair.
    while len(profiles) > 1:
        profiles = [_merge(profiles[i], profiles[i+1]) for i in range(0, len(profiles)-1, 2)] + (
            profiles[-1:] if len(profiles) % 2 else [])
    return start, end, profiles[0] if profiles else []


def trace_outline(skin, hair, strips, axis, sign, chord):
    """Follow skin and hair between samples once hair support is established."""
    start, end, profile = _profile(skin, hair, strips, axis, sign, chord)
    need(profile, "missing outline profile")
    pieces = []
    covered = jump = axial = Fraction(0)
    cursor, prior = start, None
    visible = set()
    for a, b, edge in profile:
        need(a == cursor, "gap in supported outline")
        if edge.strip is None:
            covered += b-a
        else:
            visible.add(edge.strip)
        if prior is not None:
            jump = max(jump, abs(prior.height(a)-edge.height(a)))
            axial = max(axial, abs(prior.depth(a)-edge.depth(a)))
        pieces.append(dict(strip=edge.strip, from_px=float(a), to_px=float(b),
                           offset_px=[float(sign*edge.height(t)) for t in (a, b)],
                           depth_m=[float(edge.depth(t)) for t in (a, b)]))
        cursor, prior = b, edge
    need(cursor == end, "short outline profile")
    return dict(skin_px=float(covered), max_step_px=float(jump), max_depth_step_mm=float(axial*1000),
                extra_strips=sorted(visible-set(chord["strip_ids"])), pieces=pieces)


def _visible_multiple(chord):
    """Require positive-width intervals belonging to two strips and none to skin."""
    profile = chord["between_samples"].get("profile")
    if not profile:
        return False
    ids = {piece["strip"] for piece in profile["pieces"]}
    return None not in ids and len(ids) > 1


def _unbroken(position, axis, sign, surface, strips, ranked):
    """Search the sampled alternatives, sharing one outer profile per overlapping group."""
    windows = _union((i, j) for _, i, j in ranked)
    starts = [i for i, _ in windows]
    half = Fraction(1, 2)

    @cache
    def profile(index):
        i, j = windows[index]
        # No candidate can reach farther in than its innermost endpoint
        # plus half a pixel. Use the innermost scan for the whole group.
        height = float(np.max(sign * position[i:j+1]))

        def xy(row):
            point = [row + .5, sign * height]
            return point if axis == 0 else point[::-1]

        bound = dict(start_px=xy(i), end_px=xy(j))
        _, _, pieces = _profile(*surface, strips, axis, sign, bound)
        return Fraction(height), pieces, [b for _, b, _ in pieces]

    def fits(i, j):
        base, pieces, ends = profile(bisect_right(starts, i) - 1)
        start, end = i + half, j + half
        left = sign * Fraction(float(position[i]))
        slope = (sign * Fraction(float(position[j])) - left) / (j-i)
        cursor = start
        present = set()
        for index in range(bisect_right(ends, start), len(pieces)):
            a, b, edge = pieces[index]
            if a > cursor or edge.strip is None:
                return False
            stop = min(b, end)
            # The difference between two affine functions has no
            # interior extremum. Test both sides of every step.
            for u in (cursor, stop):
                if abs(edge.height(u) + base - left - slope*(u-start)) > half:
                    return False
            present.add(edge.strip)
            if stop == end:
                return len(present) > 1
            cursor = stop
        return False

    for rank, (size, i, j) in enumerate(sorted(ranked, key=lambda r: -r[0])):
        if fits(i, j):
            return (size, i, j), rank
    return None, len(ranked)


def _review(surface, strips, axis, sign, coordinate, inverse, owners, visible, step):
    skin, hair = surface
    ranked = []
    row = spans(coordinate, inverse, visible, step, axis, owners, ranked=ranked)
    measured = {}

    def measure(chord):
        ends = (*chord["start_px"], *chord["end_px"])
        if ends not in measured:
            proof = between_samples(*hair, axis, sign, chord)
            if not proof["ruled_out"]:
                proof["profile"] = trace_outline(skin, hair, strips, axis, sign, chord)
            measured[ends] = proof
        chord["between_samples"] = measured[ends]

    multiple = row["longest_multiple"]
    for chord in (row["longest"], multiple):
        if chord and chord["span_mm"] > 10.:
            measure(chord)

    # Keep the original flags even if their longest chord is interrupted.
    best = None
    checked = len(ranked)
    if ranked and _visible_multiple(multiple):
        best, checked = multiple, 1
    elif len(ranked) > 1:
        choice, rejected = _unbroken(coordinate, axis, sign, surface, strips, ranked)
        best = _witness(choice, coordinate, inverse, axis, owners)
        if best:
            # Check the winner independently against its own two band limits.
            measure(best)
            need(_visible_multiple(best), "inconsistent outer profile")
            checked = rejected + 1
    row.update(visible_multiple=best, multiple_candidates=len(ranked), multiple_checked=checked)
    return row


def outline(surfaces, optics, width, height):
    """Compare scalp ribbons with face and both ears. Return witnesses in top-left image coordinates."""
    projected = []
    skin_surface, hair_surface, strips = surfaces
    for points, triangles in (skin_surface, hair_surface):
        vertices, step = project(points, optics, width, height)
        projected.append((vertices, triangles))
    skin, hair = projected
    def clipped(vertices):
        x, y = vertices[:, 0], vertices[:, 1]
        return int(np.count_nonzero((x < 0) | (x >= width) | (y < 0) | (y >= height)))
    result = {}
    for axis, size, labels in ((0, width, ("top", "bottom")), (1, height, ("left", "right"))):
        face, _, _ = edges(*skin, axis, size)
        line, inverse, owners = edges(*hair, axis, size, strips)
        for k, side in enumerate(labels):
            coordinate = line[k] if not k else -line[k]
            visible = (line[k] < face[k]) & (coordinate >= 0) & (coordinate < (width if axis else height))
            result[side] = _review(projected, strips, axis, 1 if k == 0 else -1, coordinate,
                                   inverse[k], owners[k], visible, step)
    need(any(row["visible"] for row in result.values()), "no outer hair outline")

    def review(field):
        return [side for side, r in result.items() if r[field] and r[field]["span_mm"] > 10.]

    return dict(sides=result, skin_vertices_outside=clipped(skin[0]), hair_vertices_outside=clipped(hair[0]),
                inspect_over_10_mm=review("longest"), multiple_over_10_mm=review("longest_multiple"),
                visible_multiple_over_10_mm=review("visible_multiple"))
