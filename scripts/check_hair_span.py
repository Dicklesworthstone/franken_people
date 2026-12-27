"""Look for a straight outer span through a specified set of scalp strips.

python3 -B scripts/check_hair_span.py out/hair bob-26 stills 2 right 11928 12520 12523

This is a targeted follow-up to study_hair.py. The caller supplies strip IDs.
Common lock membership and the visual importance of a line need separate evidence.
"""
import argparse
from collections import deque
from fractions import Fraction
from itertools import pairwise, product
import json
from math import sqrt
from pathlib import Path
import sys
from typing import NamedTuple

import numpy as np

from check_hair_outline import _profile, project
from check_hair_turn import need
from check_hairline import Groom
from study_command import digest
from study_files import matches, read
from study_hair import ANGLES, CASES, HEIGHT, WIDTH

SIDES = {"top": (0, 1), "bottom": (0, -1), "left": (1, 1), "right": (1, -1)}
HALF = Fraction(1, 2)
LIMIT_MM = 10
MAX_BOXES = 4096


class _Chord(NamedTuple):
    x: Fraction
    y: Fraction
    start: Fraction
    rise: Fraction

    @property
    def width(self):
        return self.y - self.x

    def square(self, scale):
        return (self.width**2 + self.rise**2) * scale**2

    def error(self, u, h):
        # Signed deviation times the scan width. This remains well defined
        # at a corner where the first and last pieces meet.
        return self.width*(h-self.start) - (u-self.x)*self.rise


def _runs(profile, selected):
    """Only selected strips may own a positive width. Keep both limits of each step."""
    run = []
    for left, right, edge in profile:
        if run:
            _, stop, previous = run[-1]
            # Discontinuities larger than the full band cannot fit any chord.
            if edge.strip not in selected or stop != left or abs(previous.height(left) - edge.height(left)) > 1:
                yield run
                run = []
        if edge.strip in selected:
            run.append((left, right, edge))
    if run:
        yield run


def _through(corners, u, h):
    """A full-pixel step forces the chord through its exact midpoint.

    Subdivision alone may never land on that equality. On each side of
    the rectangle one endpoint is fixed, so the signed error is linear.
    """
    for i, j in ((0, 1), (1, 3), (3, 2), (2, 0)):
        a, b = corners[i], corners[j]
        left, right = a.error(u, h), b.error(u, h)
        if left*right < 0:
            t = left/(left-right)
            yield a.x + t*(b.x-a.x), a.y + t*(b.y-a.y)


def _isolated_ends(first, last, knots):
    """Yield exact endpoints for isolated lines, None for continuous families.

    For y = m*x + b the intercept at a point (u, h) is h - m*u.
    The band at a break allows a range one pixel wide. Each end piece
    allows the interval between the intercepts of its endpoints. Try
    both orders. Each lower bound must be no larger than each upper
    bound. The resulting linear constraints on m include both limits.
    """
    def ends(piece):
        a, b, edge = piece
        pair = ((a, edge.height(a)), (b, edge.height(b)))
        return pair, pair[::-1]

    for (a, b), (c, d) in product(ends(first), ends(last)):
        lower = [a, c] + [(u, h-HALF) for u, h in knots]
        upper = [b, d] + [(u, h+HALF) for u, h in knots]
        lo, hi = Fraction(-1), Fraction(1)
        for (x, p), (y, q) in product(lower, upper):
            # p - m*x <= q - m*y
            if x < y:
                hi = min(hi, (q-p)/(y-x))
            elif x > y:
                lo = max(lo, (q-p)/(y-x))
            elif p > q:
                break
            if lo > hi:
                break
        else:
            left, right = first[2], last[2]
            if lo != hi or lo in (left.slope, right.slope):
                yield None
                continue
            bottom = max(h-lo*u for u, h in lower)
            top = min(h-lo*u for u, h in upper)
            if bottom != top:
                yield None
                continue
            x = (bottom-left.intercept)/(left.slope-lo)
            y = (bottom-right.intercept)/(right.slope-lo)
            if first[0] <= x < first[1] and last[0] < y <= last[1]:
                yield x, y


class _Inconclusive(ValueError):
    """The endpoint search stopped with unexamined boxes."""


def _endpoints(pieces, scale, *, budget=MAX_BOXES):
    """Search endpoints on the first and last pieces, retaining every internal break.

    With x and y sliding along the end pieces, the test at a fixed internal
    point (u,h) is |(y-x)h - (y-u)A(x) - (u-x)B(y)| <= (y-x)/2.
    Both signed inequalities are bilinear in x,y. If a single inequality
    fails at all four corners, it fails everywhere inside that rectangle.
    Otherwise subdivide until we have an example or a proof of exclusion.
    """
    a, b, first = pieces[0]
    c, d, last = pieces[-1]
    knots = []
    nearest = 0
    forced = None
    for (_, u, incoming), (_, _, outgoing) in pairwise(pieces):
        for edge in (incoming, outgoing):
            knots.append((u, edge.height(u)))
            nearest = max(nearest, 1 / edge.depth(u))
        if abs(incoming.height(u)-outgoing.height(u)) == 1:
            forced = u, (incoming.height(u)+outgoing.height(u))/2

    def chord(x, y):
        start = first.height(x)
        return _Chord(x, y, start, last.height(y)-start)

    def example(line):
        # Each end piece has to contribute a nonzero interval. The two
        # outside endpoints use the limits looking into the chord.
        x, y = line.x, line.y
        if x >= b or y <= c or abs(line.rise) > line.width:
            return None
        inverse = max(nearest, 1 / first.depth(x), 1 / last.depth(y))
        square = line.square(scale)
        if square <= LIMIT_MM**2 * inverse**2:
            return None
        if all(abs(line.error(u, h)) <= line.width*HALF for u, h in knots):
            return x, y, 1 / inverse, square / inverse**2
        return None

    def blocked(values, corners):
        # Valid endpoints always give positive weight to a valid corner.
        return all(test > 0 or test == 0 and (line.x == b or line.y == c)
                   for test, line in zip(values, corners, strict=True))

    # Visit siblings before subdividing again. A limiting equality in
    # one corner must not consume the whole budget ahead of another.
    pending = deque([(a, b, c, d)])
    check_lines = True
    while pending:
        if budget <= 0:
            raise _Inconclusive("inconclusive endpoint search, subdivision budget exhausted")
        budget -= 1
        lo, hi, p, q = pending.popleft()
        corners = [chord(x, y) for x, y in product((lo, hi), (p, q))]
        # Reciprocal depth is affine. Even the best choice of endpoints
        # cannot put the nearest point farther away than this bound allows.
        lower = max(nearest, 1/max(first.depth(lo), first.depth(hi)), 1/max(last.depth(p), last.depth(q)))
        # Squared length is convex, hence bounded above by its corner maximum.
        if max(line.square(scale) for line in corners) <= LIMIT_MM**2 * lower**2:
            continue
        if any(blocked((sign*line.rise-line.width for line in corners), corners) for sign in (-1, 1)):
            continue
        x, y = (lo+hi)/2, (p+q)/2
        if match := example(chord(x, y)):
            return match
        for u, h in knots:
            if any(blocked((sign*line.error(u, h)-line.width*HALF for line in corners), corners) for sign in (-1, 1)):
                break
        else:
            for line in corners:
                if match := example(line):
                    return match
            if forced:
                for left, right in _through(corners, *forced):
                    if match := example(chord(left, right)):
                        return match
            if check_lines:
                # Isolated solutions may have coordinates no bisection
                # can reach. Check them once, before the first split.
                check_lines = False
                family = False
                for ends in _isolated_ends(pieces[0], pieces[-1], knots):
                    if ends is None:
                        family = True
                    elif match := example(chord(*ends)):
                        return match
                if not family:
                    return None
            if hi-lo >= q-p:
                pending.extend(((x, hi, p, q), (lo, x, p, q)))
            else:
                pending.extend(((lo, hi, p, y), (lo, hi, y, q)))
    return None


def _describe(pieces, match, axis, sign, base):
    x, y, nearest, square = match
    start, end = pieces[0][2].height(x), pieces[-1][2].height(y)
    slope = (end-start)/(y-x)

    def xy(u, h):
        point = [float(u), float(sign*(base+h))]
        return point if axis == 0 else point[::-1]

    edges = []
    for a, b, edge in pieces:
        left, right = max(a, x), min(b, y)
        offsets = [sign * (edge.height(t)-start-slope*(t-x)) for t in (left, right)]
        need(left < right and max(map(abs, offsets)) <= HALF, "inconsistent span")
        edges.append(dict(strip=edge.strip, from_px=float(left), to_px=float(right),
                          offset_px=list(map(float, offsets)), depth_m=[float(edge.depth(t)) for t in (left, right)]))
    return dict(start_px=xy(x, start), end_px=xy(y, end), axis=axis, exact_scan_px=[str(x), str(y)],
                nearest_depth_m=float(nearest), span_mm=sqrt(float(square)), pieces=edges,
                deviation_px=max(abs(v) for e in edges for v in e["offset_px"]),
                strip_ids=sorted({e["strip"] for e in edges}))


def search(profile, selected, step, axis, sign, base, *, budget=MAX_BOXES):
    """Return one example. A shorter piece of one hair can extend onto a neighbour."""
    scale = Fraction(float(step))*1000
    unresolved = False
    for run in _runs(profile, selected):
        if len({e.strip for _, _, e in run}) < 2:
            continue
        farthest = max(e.depth(t) for a, b, e in run for t in (a, b))
        for i, (left, _, first) in enumerate(run):
            for j in range(len(run)-1, i, -1):
                width = run[j][1]-left
                # A dominant scan axis limits the chord slope to [-1,1].
                if 2*(width*scale*farthest)**2 <= LIMIT_MM**2:
                    break
                pieces = run[i:j+1]
                if all(e.strip == first.strip for _, _, e in pieces):
                    break
                try:
                    match = _endpoints(pieces, scale, budget=budget)
                except _Inconclusive:
                    unresolved = True
                    continue
                if match:
                    return _describe(pieces, match, axis, sign, base)
    need(not unresolved, "inconclusive endpoint search, subdivision budget exhausted")
    return None


def inspect(surfaces, camera, side, strips):
    selected = set(strips)
    need(len(selected) >= 2 and len(selected) == len(strips), "provide two or more distinct scalp strips")
    skin, hair, owners = surfaces
    mask = np.isin(owners, strips)
    need(set(owners[mask]) == selected, "unknown scalp strip")
    projected = []
    for points, faces in (skin, hair):
        vertices, step = project(points, camera, WIDTH, HEIGHT)
        projected.append((vertices, faces))
    axis, sign = SIDES[side]
    vertices, faces = projected[1]
    points = vertices[faces[mask].ravel(), :2]
    need(((points >= 0) & (points < [WIDTH, HEIGHT])).all(), "selected strips leave the picture")
    # The innermost selected vertex bounds every possible winning edge.
    # Include every other hair and all skin when resolving occlusion.
    base = float((sign * points[:, 1-axis]).max())

    def xy(u):
        point = [float(u), sign*base]
        return point if axis == 0 else point[::-1]

    left, right = points[:, axis].min(), points[:, axis].max()
    if left == right:
        return None
    chord = dict(start_px=xy(left), end_px=xy(right))
    _, _, profile = _profile(*projected, owners, axis, sign, chord)
    return search(profile, selected, step, axis, sign, Fraction(base))


def measure(folder, key, lane, index, side, strips):
    film = lane == "turn"
    need(0 <= index < (24 if film else len(ANGLES)), "frame index outside the study")
    report_file = folder/"report.json"
    study_hash = digest(report_file)
    report = read(report_file)
    need(report["schema"] == "frankenpeople.hair-study/2" and report["exit_status"] == 0, "incomplete study")
    cases = [row for row in report["cases"] if row["key"] == key]
    need(len(cases) == 1, "missing or duplicate head in study")
    sequence = cases[0]["film" if film else "stills"]
    model = report["exports"][key+"-warm"]
    need(model["file"] == key+"-warm.glb", "unexpected model path")
    groom = Groom(folder/model["file"])
    need(groom.sha == model["sha256"] and groom.meta["id"] == model["fit"], "changed head")
    row = sequence["frames"][index]
    dest = folder/key/lane
    capture = dest/"capture.json"
    need(matches(capture, sequence["capture"]), "changed capture")
    meta = read(capture)
    shot = meta["shots"][index]
    result = shot["result"]
    features = sorted(name for name, info in result["executed"]["features"].items() if info["ran"])
    filename = f"{index:05}.png" if film else f"{index:03}-head.png"
    time = index/10 if film else 0.
    need(meta["hashes"]["/person"] == groom.sha and meta["viewport"] == dict(width=WIDTH, height=HEIGHT)
         and filename == shot["file"] == row["file"] and matches(dest/filename, row["sha256"])
         and row["sha256"] == shot["sha256"] and result["optical"] == row["camera"]
         and features == row["features"] and not result["errors"] and not result["executed"]["missing"]
         and result["photograph"]["count"] == row["samples"] and result["photograph"]["bounce"] == row["bounce"]
         and row["time_s"] == time == shot["shot"]["time"], "frame does not match capture")
    surfaces, pose = groom.at_time(time)
    need(pose == row["pose"], "pose does not match frame")
    span = inspect(surfaces, row["camera"], side, strips)
    need(matches(report_file, study_hash) and matches(capture, sequence["capture"]), "changed study")
    return dict(study_sha256=study_hash, model_sha256=groom.sha, frame_sha256=row["sha256"],
                capture_sha256=sequence["capture"], key=key, lane=lane, index=index, side=side, selected=sorted(strips),
                camera=row["camera"], time_s=time, pose=pose, features=features, samples=row["samples"],
                bounce=row["bounce"], span=span)


def main():
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("study", type=Path, help="Complete hair study directory")
    parser.add_argument("key", choices=[f"{style}-{age}" for style, age in CASES])
    parser.add_argument("lane", choices=("stills", "turn"))
    parser.add_argument("index", type=int, help="Zero-based photograph or film frame")
    parser.add_argument("side", choices=SIDES)
    parser.add_argument("strips", nargs="+", type=int, help="Two or more distinct scalp strip IDs")
    args = parser.parse_args()
    result = dict(exit_status=1, photographic_acceptance=False, command=sys.argv, script_sha256=digest(Path(__file__)),
                  threshold_mm=LIMIT_MM, band_half_width_px=float(HALF))
    try:
        result.update(measure(args.study, args.key, args.lane, args.index, args.side, args.strips))
        result["exit_status"] = 0
    except (OSError, ValueError, KeyError, TypeError, IndexError) as err:
        result["error"] = str(err)
    print(json.dumps(result, allow_nan=False, indent=2))
    return result["exit_status"]


if __name__ == "__main__":
    sys.exit(main())
