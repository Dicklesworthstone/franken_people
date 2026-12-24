"""Numerical comparisons of rendered and privately held patches. No image registration.

Distances describe these pictures at these scales. Measurements on illuminated
sRGB images cannot recover skin reflectance or qualify a photographic likeness.
"""
import csv
from hashlib import sha256
import io
import json
import math
from pathlib import Path

import numpy as np
from PIL import Image, ImageCms, ImageOps

import appearance_capture as cap

SIDE = 160
SCALES = (1, 2, 4, 8)
AXES_DEG = (0, 90, 45, -45)
# The whole-body row uses only its exterior. Other rows show one view of each
# region, selected in the 512 px pilot before looking at revision differences.
# Square windows are (left, top, width) in the captured image.
WINDOW = {"body": (0, 0, 512), "face": (159, 150, 215), "eye": (31, 62, 420),
          "mouth": (74, 54, 364), "ear": (63, 104, 330), "hand": (118, 117, 304),
          "foot": (68, 119, 326)}
# Small, preselected skin patches for the descriptive D65 comparison. No
# reflectance claim is made about eyes, lips, nails or matte grey geometry.
SKIN = {"face": (276, 272, 34), "eye": (339, 321, 32), "mouth": (225, 325, 32),
        "ear": (95, 221, 34), "hand": (216, 153, 45), "foot": (229, 215, 40)}
DATA = {
    "nist.txt": "ce9aac735d9d83b4b874b98d45f1ebda682cdc0e652f804efe00ab2fce0c25d9",
    "CIE_xyz_1931_2deg.csv": "fa663e3535a7e0763a745993a1f0a192eb0275ac46ad2d1befd7626841e713c1",
    "CIE_std_illum_D65.csv": "e76f210bffff3d552ef7113025da5f325d5dfec200dd4b878b1a2f3a507032cb",
}


def lab(xyz, white):
    ratio = xyz / white
    d = 6 / 29
    x, y, z = np.moveaxis(np.where(ratio > d**3, np.cbrt(ratio), ratio / (3*d*d) + 4/29), -1, 0)
    return np.stack((116*y - 16, 500*(x-y), 200*(y-z)), -1)


def srgb(pixels):
    """8-bit sRGB to D65 CIELAB."""
    rgb = np.asarray(pixels, dtype=np.float64) / 255
    linear = np.where(rgb <= .04045, rgb/12.92, ((rgb + .055) / 1.055)**2.4)
    xyz = linear @ np.array([[.4124564, .3575761, .1804375],
                             [.2126729, .7151522, .0721750],
                             [.0193339, .1191920, .9503041]]).T
    return lab(xyz, np.array([.95047, 1., 1.08883]))


def reflectance(folder):
    """Integrate NIST average spectra against the CIE 1931 2° observer, 360–830 nm."""
    for name, expected in DATA.items():
        cap.require(cap.digest(folder / name) == expected, "different colour data " + name)
    with (folder / "nist.txt").open(encoding="cp1252", newline="") as f:
        rows = list(csv.reader(f))
    averages = [i for i, column in enumerate(rows[7]) if column == "Average"]
    cap.require(len(averages) == 100, "expected 100 average NIST spectra")
    table = np.asarray([[float(row[i]) for i in [0, *averages]] for row in rows[8:]])
    obs = np.loadtxt(folder / "CIE_xyz_1931_2deg.csv", delimiter=",")
    light = np.loadtxt(folder / "CIE_std_illum_D65.csv", delimiter=",")
    wavelength = obs[:, 0]
    weights = obs[:, 1:] * np.interp(wavelength, light[:, 0], light[:, 1])[:, None]
    samples = np.array([np.interp(wavelength, table[:, 0], r) for r in table[:, 1:].T])
    return lab(samples @ weights, weights.sum(0))


def patch(image, box):
    """Sample a square window for analysis only. Never write reference pixels."""
    x, y, extent = box
    cap.require(extent > 0 and x >= 0 and y >= 0 and x+extent <= image.width and y+extent <= image.height,
                "window outside picture")
    return srgb(image.crop((x, y, x+extent, y+extent)).resize((SIDE, SIDE), Image.Resampling.LANCZOS))


def read_rgb(path):
    with Image.open(path) as image:
        image = ImageOps.exif_transpose(image)
        profile = image.info.get("icc_profile")
        if profile:
            return ImageCms.profileToProfile(image, ImageCms.ImageCmsProfile(io.BytesIO(profile)),
                                             ImageCms.createProfile("sRGB"), outputMode="RGB")
        return image.convert("RGB")


def silhouette(image):
    """The standing study uses a plain background. Ignore all interior colours.

    Sampling the left and right exterior per row discards gaps between
    limbs, as well as clothes and all tones inside the outline.
    """
    background = np.median(np.vstack((image[:, :3], image[:, -3:])), axis=(0, 1))
    inside = np.linalg.norm(image - background, axis=-1) > 9
    cap.require(.04 < inside.mean() < .7, "body outline could not be separated")
    filled = np.maximum.accumulate(inside, axis=1) & np.maximum.accumulate(inside[:, ::-1], axis=1)[:, ::-1]
    return np.stack((filled * 100., np.zeros_like(filled), np.zeros_like(filled)), axis=-1)


def pyramid(image):
    for step in SCALES:
        yield step, image
        h, w, _ = image.shape
        image = image.reshape(h//2, 2, w//2, 2, 3).mean(axis=(1, 3))


def local(image):
    """Symmetric derivatives and the deviation from a four-neighbour mean."""
    left, right = image[1:-1, :-2], image[1:-1, 2:]
    up, down = image[:-2, 1:-1], image[2:, 1:-1]
    detail = image[1:-1, 1:-1] - (left + right + up + down) / 4
    dx, dy = (right - left) / 2, (down - up) / 2
    return dx, dy, detail


def projections():
    """Fixed unit directions on the nine-dimensional filter-response sphere."""
    sample = np.random.Generator(np.random.PCG64(17)).standard_normal((32, 9))
    return sample / np.linalg.norm(sample, axis=1)[:, None]


def bands(image):
    directions = projections()
    for scale, level in pyramid(image):
        dx, dy, detail = local(level)
        data = np.concatenate([dx, dy, detail], axis=2).reshape(-1, 9)
        dots = np.einsum("nc,dc->dn", data, directions)
        # Quantiles of equally weighted samples give exact empirical W1 on
        # each line. A separate gradient comparison gives an interpretable axis.
        x, y = dx[..., 0], dy[..., 0]
        bright = np.stack([x, y, (x+y)/math.sqrt(2), (x-y)/math.sqrt(2)])
        yield scale, (np.sort(dots, axis=1), np.sort(bright.reshape(4, -1), axis=1),
                      float(np.std(detail[..., 0])))


def compare(a, b):
    cap.require(a.shape == b.shape == (SIDE, SIDE, 3), "different patch sizes")
    return distance(bands(a), bands(b))


def distance(a, b):
    """Compute per-level distances from two equally sampled response sets."""
    result = []
    for (step, (p, x, left)), (other, (q, y, right)) in zip(a, b, strict=True):
        cap.require(step == other and p.shape == q.shape and x.shape == y.shape, "different scales")
        distances = np.mean(np.abs(p - q), axis=1)
        along = np.mean(np.abs(x - y), axis=1)
        i = int(np.argmax(distances))
        result.append(dict(step_px=step, sliced_w1=float(distances.mean()),
                           strongest_projection=i, projection_w1=float(distances[i]),
                           contrast_lstar=left, reference_contrast_lstar=right,
                           direction_deg=AXES_DEG[int(np.argmax(along))], axis_w1=along.tolist(),
                           direction_w1=float(along.max()), signed_contrast_gap=left-right))
    cap.require(tuple(entry["step_px"] for entry in result) == SCALES, "incomplete pyramid")
    return dict(sliced_w1=float(np.mean([r["sliced_w1"] for r in result])), bands=result)


def repetition(lightness):
    """Strongest residual correlation at a nonlocal horizontal or vertical lag."""
    detail = local(lightness[..., None])[2][..., 0]
    detail -= detail.mean()
    best = (0., 0, 0)
    for direction, m in [(0, detail), (90, detail.T)]:
        for lag in range(8, m.shape[1]//2 + 1):
            a, b = m[:, :-lag], m[:, lag:]
            norm = math.sqrt(np.sum(a*a) * np.sum(b*b))
            if norm > 1e-10:
                best = max(best, (float(np.sum(a*b)/norm), lag, direction))
    return dict(correlation=best[0], lag_px=best[1], direction_deg=best[2])


def highlights(light):
    """Median horizontal and vertical bright-lobe widths at half prominence.

    A line may have no bounded peak. Never use a clipped edge or report a
    missing width as zero. The denominator and exclusions travel with it.
    """
    widths = []
    threshold = float(np.percentile(light, 95))
    for level in (light, light.T):
        for row in level:
            at = int(row.argmax())
            if row[at] < threshold or at == 0 or at == len(row)-1:
                continue
            floor = max(row[:at].min(), row[at+1:].min())
            if row[at] - floor < 1:
                continue
            half = (floor + row[at])/2
            before, after = np.flatnonzero(row[:at] <= half), np.flatnonzero(row[at+1:] <= half)
            if not (len(before) and len(after)):
                continue
            a, b = before[-1], at + after[0] + 1
            left = a + (half - row[a]) / (row[a+1] - row[a])
            right = b - (half - row[b]) / (row[b-1] - row[b])
            widths.append(right - left)
    return dict(width_px=float(np.median(widths)) if widths else None, profiles=len(widths))


def edge_colour(image):
    """Signed chroma change across the strongest 10% of luminance gradients."""
    dx, dy, _ = local(image)
    high = np.where((np.abs(dx[..., 0]) > np.abs(dy[..., 0]))[..., None], dx, dy)
    size = np.abs(high[..., 0])
    selected = high[(size >= np.percentile(size, 90)) & (size > 0)]
    cap.require(len(selected) > 0, "no resolved edges")
    signed = -2 * np.sign(selected[:, :1]) * selected[:, 1:]
    return dict(dark_minus_light_ab=np.median(signed, axis=0).tolist(), edges=len(selected))


def curvature(values, outline):
    """Turning of the exterior or, in a close crop, a strong edge within it.

    The three points used for a turn must be on a continuous trace.
    Large jumps typically switch to a different feature or the other limb.
    """
    turns = []
    for z in ([values] if outline else [values, values.T]):
        if outline:
            paths = [z.argmax(axis=1), len(z)-1-z[:, ::-1].argmax(axis=1)]
            valid = z.max(axis=1) > 0
        else:
            strength = np.abs(z[:, 2:] - z[:, :-2])
            paths = [1 + strength.argmax(axis=1)]
            valid = strength.max(axis=1) > 1.
        for points in paths:
            slope = np.diff(points)
            ok = valid[2:] & valid[1:-1] & valid[:-2] & (np.abs(slope[:-1]) <= 6) & (np.abs(slope[1:]) <= 6)
            turns.extend(np.abs(np.diff(np.arctan(slope)))[ok])
    return dict(mean_turn_rad=float(np.mean(turns)) if turns else None, samples=len(turns),
                trace="outer silhouette" if outline else "strongest local edge")


def describe(image, region):
    cap.require(np.isfinite(image).all() and np.ptp(image[..., 0]) > 1., "unreadable or blank image")
    is_body = region == "body"
    lightness = image[..., 0]
    fields = dict(curvature=curvature(lightness, is_body))
    if not is_body:
        fields.update(peak=highlights(lightness), edges=edge_colour(image),
                      median_lab=np.median(image, axis=(0, 1)).tolist(), periodicity=repetition(lightness))
    return fields


def palettes(rgb, region, spectra):
    """Distance from recorded skin patch to percentiles of the forearm observations.

    All 100 observations are pooled. Neither a synthetic palette nor a
    reference photograph is assigned to an individual spectrum.
    """
    if region not in SKIN:
        return None
    x, y, width = SKIN[region]
    tile = srgb(rgb.crop((x, y, x+width, y+width)))
    colour = np.median(tile, axis=(0, 1))
    low, high = np.percentile(spectra, [5, 95], axis=0)
    return dict(pixels=width**2, lab=colour.tolist(), outside_lab=(colour-np.clip(colour, low, high)).tolist(),
                delta_e76_to_median=float(np.linalg.norm(colour-np.median(spectra, axis=0))))


def references(folder):
    """Read a fixed private comparison corpus, never its pixels into product or log data."""
    path = folder / "manifest.json"
    cap.require(not folder.resolve().is_relative_to(cap.ROOT), "reference folder must be outside Git")
    manifest = json.loads(path.read_bytes())
    cap.require(set(manifest) == set(cap.SHOTS), "missing or extra reference region")
    result = {}
    for region, item in manifest.items():
        for key in ("source", "license", "author", "camera", "light"):
            cap.require(isinstance(item[key], str) and item[key].strip(), f"missing {region} {key}")
        source = (folder / item["file"]).resolve()
        cap.require(item["region"] == region and source.parent == folder.resolve(), "wrong reference region or path")
        cap.require(cap.digest(source) == item["sha256"], "changed reference " + region)
        image = read_rgb(source)
        if region == "body":
            # Centre the full standing pose with plain side margins.
            image = ImageOps.pad(image, (image.height, image.height), color=image.getpixel((0, 0)))
        sample = patch(image, item["window"])
        angle = item["rotate_deg"]
        cap.require(angle in (0, 180), "unsupported reference orientation")
        if angle:
            sample = sample[::-1, ::-1]
        result[region] = silhouette(sample) if region == "body" else sample
    cap.require(cap.digest(path) == "c21aec523d3f160184a3d719b1dcf9e4bd863944ec03e9d4001950de04fb7741",
                "different private comparison manifest")
    return result


def sample(source, region):
    image = read_rgb(source)
    cap.require(image.size == (cap.SIZE, cap.SIZE), "wrong size")
    data = patch(image, WINDOW[region])
    return (silhouette(data) if region == "body" else data), image


def check_camera(saved, result):
    """Read back the actual transform, lens, aperture and panel energies in Blender units."""
    cam = result["optical"]
    x, y, z = cam["position"]
    position = [x, -z, y]
    x, y, z = cam["focus"]
    back = np.asarray(position) - [x, -z, y]
    back /= np.linalg.norm(back)
    right = np.cross([0, 0, 1], back)
    right /= np.linalg.norm(right)
    up = np.cross(back, right)
    roll = math.radians(cam["roll"])
    c, s = math.cos(roll), math.sin(roll)
    axes = np.stack([right*c + up*s, up*c - right*s, back], axis=1)
    w, x, y, z = saved["quaternion_wxyz"]
    actual = cap.matrix((x, y, z, w), position)
    # Blender stores settings and transforms in single precision.
    focal = 12 / math.tan(math.radians(cam["fov"]) / 2)
    stop = focal / (2000 * result["photograph"]["lensRadiusM"])
    power = [math.pi * p["lux"] * np.dot(p["at"], p["at"]) for p in result["lights"]]
    cap.require(np.allclose(saved["position_m"], position, rtol=0, atol=cap.DISTANCE_M)
                and np.allclose(actual[:3, :3], axes, rtol=0, atol=1e-6)
                and abs(saved["focus_m"] - cam["sharp"]) < cap.DISTANCE_M
                and math.isclose(saved["focal_mm"], focal, rel_tol=1e-6)
                and math.isclose(saved["f_stop"], stop, rel_tol=1e-6),
                "changed path tracer camera")
    cap.require(len(saved["power"]) == len(power)
                and np.allclose(saved["power"], power, rtol=1e-6, atol=0), "changed panel power")


def diagnostic(root, cache, subject, part, blender, run):
    """Render or recheck one static file. Read all settings from the captured exposure."""
    scene = root / subject
    target = cache / subject / part
    script = Path(__file__).with_name("appearance_pathtrace.py")
    if blender:
        target.parent.mkdir(parents=True, exist_ok=True)
        run(target.with_suffix(".log"), blender, "-b", "-noaudio", "--factory-startup",
            "--disable-autoexec", "-t", "2", "--python-exit-code", "4", "-P", script,
            "--", scene, target, part)
    model = cap.digest(scene / (part + ".glb"))
    receipts = []
    for light in cap.LIGHTS:
        group = part + "-" + light
        capture = scene / group / "capture.json"
        original = json.loads(capture.read_bytes())
        proof = target / group / "diagnostic.json"
        result = json.loads(proof.read_bytes())
        cap.require(result["engine"] == "CYCLES" and result["tone"] == "AgX" and result["model"] == model and
                    result["source"] == cap.digest(capture) and result["script_sha256"] == cap.digest(script)
                    and (result["samples"], result["seed"], result["bounces"]) == (96, 23, 1),
                    "different path tracer inputs")
        for saved, entry in zip(result["frames"], original["shots"], strict=True):
            frame = target / group / entry["file"]
            cam = entry["result"]["optical"]
            cap.require(saved["source_frame"] == entry["sha256"] and saved["optical"] == cam and
                        saved["view"] == entry["result"]["view"] and saved["light"] == light
                        and saved["file"] == entry["file"] and
                        saved["sha256"] == cap.digest(frame), "changed diagnostic " + entry["file"])
            check_camera(saved, entry["result"])
        receipts.append(dict(path=str(proof.relative_to(cache)), sha256=cap.digest(proof),
                             version=result["blender"], frames=len(result["frames"])))
    return receipts


def diagnostics(root, cache, blender, jobs, run, log):
    from concurrent.futures import ThreadPoolExecutor

    def task(key):
        subject, part = key
        row = dict(name="offline comparison", subject=subject, part=part, exit_status=1)
        try:
            row["reports"] = diagnostic(root, cache, subject, part, blender, run)
            row["exit_status"] = 0
        except Exception as exc:
            row["error"] = str(exc)
        print(subject, part, "offline", row.get("error", "ok"), flush=True)
        return row

    work = [(subject, part) for subject in cap.SUBJECTS for part in cap.PARTS]
    with ThreadPoolExecutor(max_workers=jobs) as pool:
        rows = list(pool.map(task, work))
    log["checks"].extend(rows)
    cap.require(all(not row["exit_status"] for row in rows), "incomplete offline comparison")


def controls(original, other):
    """Deliberate defects in memory only. Exercise the same statistic used for the study."""
    def smooth(a, axis):
        pad = [(0, 0)] * a.ndim
        pad[axis] = (1, 1)
        b = np.moveaxis(np.pad(a, pad, mode="reflect"), axis, 0)
        return np.moveaxis((b[:-2] + 2*b[1:-1] + b[2:]) / 4, 0, axis)

    def score(a, b):
        return compare(a, b)["sliced_w1"]

    noise = original.copy()
    noise[..., 0] += np.random.Generator(np.random.PCG64(131)).normal(0., 2., noise.shape[:2])
    tile = np.tile(original[64:96, 64:96], (5, 5, 1))
    samples = dict(blur=smooth(smooth(original, 1), 0), noise=noise,
                   gain=original * [1.1, 1., 1.], tile=tile)
    values = {key: score(x, original) for key, x in samples.items()}
    identical = score(original, original)
    cap.require(identical == 0 and all(v > identical for v in values.values()), "undetected defect")
    cap.require(score(noise, original) == values["noise"], "non-deterministic distance")
    periodic = repetition(tile[..., 0])["correlation"]
    cap.require(periodic > .999 and periodic > repetition(original[..., 0])["correlation"],
                "missed repeating tile")

    def crop(a, x):
        # Two overlapping 144 px windows, brought back to the protocol grid
        # by the same nearest-neighbour sampling.
        index = np.arange(SIDE) * 144 // SIDE
        return a[index[:, None]+8, index[None, :]+x]

    one, adjacent = crop(original, 0), crop(original, 16)
    same, different = score(one, adjacent), score(one, crop(other, 0))
    cap.require(same < different, "different region closer than adjacent crop")
    return dict(identical=identical, **values, tile_correlation=periodic,
                adjacent_crop=same, different_region=different)
