"""Measure the resting lips and the height of the brows of eight adults on their exported heads.

python3 scripts/check_lips.py target/release/people out/lips
Requires NumPy and Pillow. The folder must be new. Prints one JSON line per head and a summary, and writes
both to lips.json there. With --heads FILE.glb ... it measures finished exports of `people portrait` instead.

The face is seen straight from the front at 0.1 mm. The red is what is redder than halfway between the lips
and the skin around them. The line between the lips is a groove in the skin. It ends at the outermost
place where the skin lies more than 0.5 mm behind its neighbours 2.5 mm above and below. A line that runs on
past the red looks like a cut in the cheek, so both must end within 1 mm of each other.

The height of a brow is taken straight above the pupil, from the edge of the upper lid to the lowest hairs, as on a
photograph from the front. Brows that sit too low look angry. People differ a lot in this, so single heads are not
judged. The average of four or more heads of one sex must lie within half a standard deviation of the published mean.
"""
import argparse
from concurrent.futures import ThreadPoolExecutor
import json
from pathlib import Path
import subprocess

import numpy as np

from check_person import Fault, need, read
from check_sheet import images, look

PEOPLE = {
    "man-24": "24y man 183cm 76kg face 1", "man-38": "38y man 180cm 80kg face 3",
    "man-52": "52y man 174cm 88kg face 5", "man-66": "66y man 171cm 74kg face 8",
    "woman-22": "22y woman 170cm 60kg face 2", "woman-31": "31y woman 168cm 62kg face 4",
    "woman-47": "47y woman 163cm 70kg face 6", "woman-63": "63y woman 160cm 58kg face 7",
}
STEP = .1
SPAN = round(2.5 / STEP)
X = np.arange(-34, 34 + STEP / 2, STEP)
AHEAD_MM = 1.
LINE_MM = .5
# Mean and standard deviation in mm of 50 men and 50 women, by three-dimensional photographs.
# Menendez Lopez-Mateos et al. 2019, table 2: width ChR-ChL and height of the red Ls-Li.
# Height of the red of the upper lip as a share of the lower: Farkas et al. 1984, 50 men and 39 women.
NORMS = {"male": dict(width=(51.11, 4.77), red=(13.07, 3.75), share=(.857, .201)),
         "female": dict(width=(47.34, 3.65), red=(11.83, 2.45), share=(.904, .148))}
# Mean and standard deviation in mm of 160 men and 160 women of 10 to 89, on photographs from the front.
# Van den Bosch et al. 1999, UL-BR: upper lid to lower margin of the brow, over the middle of the pupil.
BROWS = {"male": (9.4, 4.1), "female": (11.8, 3.9)}
# The hair ends with the lashes of all four lids. The file states how many strands of the brows come before them.
LASHES = 364


def front(face, image):
    """Depth and colour of the foremost skin around the mouth, on a grid of STEP millimetres."""
    p = face["POSITION"].astype(float) * 1000
    # The foremost point of the head is the tip of the nose. The mouth lies below it.
    tip = p[p[:, 2].argmax()]
    y = np.arange(tip[1] - 62, tip[1] + 6, STEP)
    p = (p - [X[0], y[0], 0]) / [STEP, STEP, 1]
    tri = p[face["faces"]]
    lo = np.ceil(tri[:, :, :2].min(1)).astype(int)
    hi = np.floor(tri[:, :, :2].max(1)).astype(int)
    keep = (hi >= lo).all(1) & (hi >= 0).all(1) & (lo < [len(X), len(y)]).all(1) & (tri[:, :, 2].max(1) > tip[2] - 60)
    depth = np.full((len(X), len(y)), -np.inf)
    # Place on the sheet and colour of the point. A renderer multiplies the sheet by the latter.
    paint = np.hstack([face["TEXCOORD_1"], face["COLOR_0"]]).astype(float)[face["faces"]]
    drawn = np.zeros((*depth.shape, 5))
    for t, a, b, w in zip(tri[keep], np.maximum(lo[keep], 0), np.minimum(hi[keep], np.array(depth.shape) - 1),
                          paint[keep], strict=True):
        i, j = np.meshgrid(np.arange(a[0], b[0] + 1), np.arange(a[1], b[1] + 1), indexing="ij")
        (ux, uy), (vx, vy) = t[1, :2] - t[0, :2], t[2, :2] - t[0, :2]
        area = ux * vy - uy * vx
        if abs(area) < 1e-12:
            continue
        dx, dy = i - t[0, 0], j - t[0, 1]
        r, s = (dx * vy - dy * vx) / area, (dy * ux - dx * uy) / area
        z = t[0, 2] + r * (t[1, 2] - t[0, 2]) + s * (t[2, 2] - t[0, 2])
        hit = (r >= -1e-9) & (s >= -1e-9) & (r + s <= 1 + 1e-9) & (z > depth[i, j])
        depth[i[hit], j[hit]] = z[hit]
        drawn[i[hit], j[hit]] = (w[0] + r[..., None] * (w[1] - w[0]) + s[..., None] * (w[2] - w[0]))[hit]
    # Beside a small chin the view passes the face, well below the mouth.
    need(np.isfinite(depth[np.abs(X) < 25, :len(y) - 80]).all(), "there is a hole in the skin around the mouth")
    sheet = look(image, drawn[..., :2].reshape(-1, 2)).reshape(*depth.shape, 3) / 255
    sheet = np.where(sheet <= .04045, sheet / 12.92, ((sheet + .055) / 1.055) ** 2.4)
    return y, depth, sheet * drawn[..., 2:]


def end(share, start):
    """First column outwards from `start` where the share falls below a half, between columns."""
    below = np.flatnonzero(share[start:] < .5)
    need(len(below) and below[0] > 0, "no end was found beside the mouth")
    k = start + below[0]
    return k - 1 + (share[k - 1] - .5) / (share[k - 1] - share[k])


def measure(y, depth, colour):
    mid = len(X) // 2
    # Depth of each point behind the line between its neighbours 2.5 mm above and below.
    groove = np.zeros_like(depth)
    groove[:, SPAN:-SPAN] = (depth[:, :-2 * SPAN] + depth[:, 2 * SPAN:]) / 2 - depth[:, SPAN:-SPAN]
    centre = np.abs(X) < 12
    # Red against green does not depend on how light the skin is.
    tint = np.log(colour[..., 0] + 1e-4) - np.log(colour[..., 1] + 1e-4)
    rows = np.arange(len(y))
    # The line between the lips is the deepest groove in the middle, followed outwards from there.
    low, high = np.searchsorted(y, [y[0] + 14, y[-1] - 24])
    seam = np.empty(len(X), int)
    seam[mid] = low + np.median(groove[centre][:, low:high], axis=0).argmax()
    reach = round(1. / STEP)
    for way in (1, -1):
        at = seam[mid]
        for k in range(mid + way, len(X) if way > 0 else -1, way):
            near = slice(at - reach, at + reach + 1)
            at = at - reach + int(np.argmax(groove[k, near] - .002 * np.abs(rows[near] - at)))
            seam[k] = at
    beside = np.abs(rows - seam[:, None]) * STEP < 6
    need(np.isfinite(depth[beside]).all(), "there is a hole in the skin beside the mouth")
    cut = groove[np.arange(len(X)), seam]
    # Follow the lower lip 1 to 3 mm below the line, and the skin beside the mouth at the same height.
    band = np.stack([tint[np.arange(len(X)), seam - round(d / STEP)] for d in np.arange(1, 3.01, STEP)])
    band = np.median(band, axis=0)
    band = np.convolve(np.pad(band, 5, mode="edge"), np.ones(11) / 11, mode="valid")
    skin = np.median(band[np.abs(X) > 31])
    red = (band - skin) / (np.median(band[centre]) - skin)
    drawn = X[cut > LINE_MM]
    start = mid + round(12 / STEP)
    ends = dict(line=dict(left=drawn.max(), right=-drawn.min()),
                red=dict(left=(end(red, start) - mid) * STEP, right=(end(red[::-1], start) - mid) * STEP))
    # Height of the red at the middle, out to where it is half as red as the lip beside the line.
    column = np.median(tint[mid - 10:mid + 11], axis=0)
    share = (column - skin) / (np.median(band[centre]) - skin)
    at = seam[mid]
    up = end(np.convolve(share, np.ones(5) / 5, "same"), at + round(1 / STEP)) - at
    down = end(np.convolve(share, np.ones(5) / 5, "same")[::-1], len(y) - 1 - at + round(1 / STEP)) - (len(y) - 1 - at)
    return dict(line_mm=ends["line"], red_mm=ends["red"], groove_mm=float(np.median(cut[centre])),
                groove_past_red_mm={side: float(cut[mid + s * round((ends["red"][side] + 2) / STEP)])
                                    for side, s in (("left", 1), ("right", -1))},
                width_mm=ends["line"]["left"] + ends["line"]["right"],
                upper_red_mm=up * STEP, lower_red_mm=down * STEP)


def lids(meshes):
    """Height in mm of the lower edge of each brow above the edge of the upper lid."""
    hair = meshes["hair"]
    p = hair["POSITION"].astype(float) * 1000
    # Each quad advances two vertices. The next strand skips its tip.
    quads = hair["faces"].reshape(-1, 6)
    first = np.r_[0, np.flatnonzero(np.diff(quads[:, 0]) != 2) + 1, len(quads)]
    count = hair["extras"]["brows"]
    need(count > 0 and len(set(np.diff(first)[-LASHES:])) == 1, "the hair does not end with brows and lashes")
    brow = p[np.unique(quads[first[-1 - LASHES - count]:first[-1 - LASHES]])]
    # A strand starts with the two vertices of its root.
    root = p[quads[first[-1 - LASHES:-1], :2]].mean(1)
    heights = {}
    for side, name in (("left", "globe_L"), ("right", "globe_R")):
        eye = meshes[name]["POSITION"].astype(float) * 1000
        eye = (eye.min(0) + eye.max(0)) / 2
        lid = root[(np.abs(root[:, 0] - eye[0]) < 2) & (root[:, 1] > eye[1]), 1]
        edge = brow[np.abs(brow[:, 0] - eye[0]) < 1.5, 1]
        need(len(lid) and len(edge), "no brow or no lashes above the pupil")
        # Single stray hairs do not make the edge.
        heights[side] = np.percentile(edge, 3) - np.median(lid)
    return heights


def judge(found, sex):
    for side in ("left", "right"):
        ahead = found["line_mm"][side] - found["red_mm"][side]
        need(abs(ahead) <= AHEAD_MM, f"{side}: the line ends {ahead:+.2f} mm from the end of the red")
    upper, lower = found["upper_red_mm"], found["lower_red_mm"]
    for name, value in (("width", found["width_mm"]), ("red", upper + lower), ("share", upper / lower)):
        mean, spread = NORMS[sex][name]
        need(abs(value - mean) <= 2 * spread, f"{name} of {value:.2f} against {mean} +- {2 * spread:.2f}")


def rounded(value):
    if isinstance(value, dict):
        return {k: rounded(v) for k, v in value.items()}
    return round(float(value), 3)


def inspect(path, sex):
    extras, meshes, digest = read(path)
    y, depth, colour = front(meshes["face"], images(path)["face"])
    found = measure(y, depth, colour)
    found["brow_mm"] = lids(meshes)
    row = dict(head=path.stem, sex=sex, model=extras["model"], **rounded(found), sha256=digest)
    try:
        judge(found, sex)
        # Lips painted a tenth narrower over the same line must be refused.
        at = np.clip(np.round((X / .9 - X[0]) / STEP).astype(int), 0, len(X) - 1)
        try:
            judge(measure(y, depth, colour[at]), sex)
        except Fault as fault:
            row["narrow_lips"] = f"refused: {fault}"
        else:
            raise Fault("accepted lips a tenth narrower than their line")
        row["ok"] = True
    except Fault as fault:
        row.update(ok=False, fault=str(fault))
    return row


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("people", type=Path, nargs="?")
    parser.add_argument("folder", type=Path, nargs="?")
    parser.add_argument("--heads", type=Path, nargs="+", help="finished exports, named man-* or woman-*")
    parser.add_argument("--jobs", type=int, default=4)
    args = parser.parse_args()
    if bool(args.heads) == bool(args.folder):
        parser.error("give either a program and a new folder, or --heads")

    def one(name):
        path = args.folder / f"{name}.glb"
        sex = "female" if name.startswith("woman") else "male"
        run = subprocess.run([args.people.resolve(), "portrait", PEOPLE[name], "-o", path], capture_output=True, text=True)
        if run.returncode:
            return dict(head=name, sex=sex, ok=False, fault=f"export failed: {run.stderr.strip()}")
        return inspect(path, sex)

    if args.folder:
        args.folder.mkdir(parents=True)
    with ThreadPoolExecutor(args.jobs) as pool:
        if args.heads:
            rows = list(pool.map(lambda p: inspect(p, "female" if p.stem.startswith("woman") else "male"), args.heads))
        else:
            rows = list(pool.map(one, PEOPLE))
    for row in rows:
        print(json.dumps(row), flush=True)
    means, faults = {}, [f"{r['head']}: {r['fault']}" for r in rows if not r["ok"]]
    for sex, (mean, spread) in BROWS.items():
        found = [sum(r["brow_mm"].values()) / 2 for r in rows if r["sex"] == sex and "brow_mm" in r]
        if len(found) >= 4:
            means[sex] = round(float(np.mean(found)), 3)
            if abs(means[sex] - mean) > spread / 2:
                faults.append(f"{sex} brows {means[sex]:.1f} mm above the lid on average, against {mean} +- {spread / 2}")
    summary = dict(ok=not faults, heads=len(rows), step_mm=STEP, line_to_red_mm=AHEAD_MM, line_deeper_than_mm=LINE_MM,
                   norms=NORMS, brow_mm=means, brow_norms=BROWS)
    print(json.dumps(summary))
    if args.folder:
        (args.folder / "lips.json").write_text(json.dumps(dict(summary, rows=rows), indent=1) + "\n")
    if not summary["ok"]:
        raise SystemExit("failed: " + "; ".join(faults))


if __name__ == "__main__":
    main()
