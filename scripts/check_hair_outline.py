"""Find straight spans on the *outer* silhouette at a recorded head camera.

Read the triangles before shading. A long span is a place to look on the
matched photograph. It could be a single stray hair, a shallow curve below
pixel resolution, or several small strands. This does not find interior edges.
"""
from math import radians, tan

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


def spans(position, inverse, visible, step, axis, owners=None):
    """Search complete chords, testing every intermediate sample against the endpoints."""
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
        if owners is not None and (multiple is None or sizes[k] > multiple[0]):
            changes = np.flatnonzero(owners[i+1:end+1] != owners[i])
            if len(changes):
                first = int(changes[0])
                k = first + int(sizes[first:].argmax())
                if sizes[k] > 0 and (multiple is None or sizes[k] > multiple[0]):
                    multiple = (float(sizes[k]), i, i+k+1)

    def witness(choice):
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

    return dict(visible=int(visible.sum()), runs=runs, longest=witness(best), longest_multiple=witness(multiple))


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
            result[side] = spans(coordinate, inverse[k], visible, step, axis, owners[k])
    need(any(row["visible"] for row in result.values()), "no outer hair outline")

    def review(field):
        return [side for side, r in result.items() if r[field] and r[field]["span_mm"] > 10.]

    return dict(sides=result, skin_vertices_outside=clipped(skin[0]), hair_vertices_outside=clipped(hair[0]),
                inspect_over_10_mm=review("longest"), multiple_over_10_mm=review("longest_multiple"))
