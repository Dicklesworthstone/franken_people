"""Compare paired exposure sets and report where their distributions disagree.

The routing labels are hypotheses for inspection. Two lamps, one diagnostic
renderer and one private picture per region cannot isolate physical causes.
"""
from collections import Counter, defaultdict
from concurrent.futures import ThreadPoolExecutor
import csv
import json
from pathlib import Path
import sys

import numpy as np
import PIL

import appearance_capture as cap
import appearance_metrics as metrics


def levels(patch):
    cap.require(patch.shape == (metrics.SIDE, metrics.SIDE, 3), "wrong patch size")
    return list(metrics.bands(patch))


def coarse(comparison):
    """Use 4 and 8 px for triage so path sampling noise has less influence."""
    return sum(b["sliced_w1"] for b in comparison["bands"][-2:]) / 2


def cause(region, row, lamp):
    """Route each same-file pair; retain the three distances used to decide."""
    if region == "body":
        return "shape"
    a, b, c = [coarse(row[key]) for key in ("studio_reference", "offline_reference", "studio_offline")]
    if min(coarse(lamp["studio"]), coarse(lamp["offline"])) > max(a, b):
        return "light"
    if b < a and c > b:
        return "renderer"
    return "surface"


def pair(root, cache, frames, subject, region, target, spectra):
    """Use identical source windows under the two lamps for each file."""
    views, rows = {}, []
    for light in cap.LIGHTS:
        key = subject, region, light
        file = frames[key]
        sources = {"studio": root / subject, "offline": cache / subject / file["part"]}
        row = dict(subject=subject, tone=cap.SUBJECTS[subject][1], region=region, light=light)
        for engine, folder in sources.items():
            path = folder / file["file"]
            data, rgb = metrics.sample(path, region)
            views[engine, light] = levels(data)
            row[engine] = dict(sha256=cap.digest(path), features=metrics.describe(data, region),
                               colour=metrics.palettes(rgb, region, spectra))
            row[engine + "_reference"] = metrics.distance(views[engine, light], target)
        cap.require(row["studio"]["sha256"] == file["sha256"], "input changed during scoring")
        row["studio_offline"] = metrics.distance(views["studio", light], views["offline", light])
        rows.append(row)
    lamp = {engine: metrics.distance(*(views[engine, light] for light in cap.LIGHTS))
            for engine in ("studio", "offline")}
    for row in rows:
        row["inspect"] = cause(region, row, lamp)
    return rows, dict(subject=subject, region=region, distances=lamp)


def difference(x, y):
    return None if x is None or y is None else x-y


def numbers(row, ref):
    """Numeric columns for the spread table. Signed gaps are first minus second."""
    for name in ("studio_reference", "offline_reference", "studio_offline"):
        d = row[name]
        yield name + "_sliced_w1", d["sliced_w1"]
        for band in d["bands"]:
            key = f'{name}_{band["step_px"]}px_'
            for field in ("sliced_w1", "signed_contrast_gap", "direction_w1"):
                yield key + field, band[field]
            for angle, w1 in zip(metrics.AXES_DEG, band["axis_w1"], strict=True):
                yield key + f"axis_{angle}deg_w1", w1
    for engine in ("studio", "offline"):
        entry = row[engine]
        data = entry["features"]
        turn = "mean_turn_rad"
        yield engine + "_turn_gap_rad", difference(data["curvature"][turn], ref["curvature"][turn])
        if entry["colour"] is None:
            continue
        yield engine + "_width_gap_px", difference(data["peak"]["width_px"], ref["peak"]["width_px"])
        yield engine + "_repeat_correlation", data["periodicity"]["correlation"]
        for i, label in enumerate("ab"):
            field = "dark_minus_light_ab"
            yield engine + "_edge_gap_" + label, data["edges"][field][i] - ref["edges"][field][i]
        for i, label in enumerate("Lab"):
            yield engine + "_patch_" + label, entry["colour"]["lab"][i]
            yield engine + "_outside_p05_p95_" + label, entry["colour"]["outside_lab"][i]
        yield engine + "_d65_delta_e76", entry["colour"]["delta_e76_to_median"]


def identity(row):
    return row["subject"], row["region"], row["light"]


def index(report):
    expected = {(s, r, light) for s in cap.SUBJECTS for r in cap.SHOTS for light in cap.LIGHTS}
    rows = {identity(row): row for row in report["views"]}
    cap.require(len(rows) == len(report["views"]) and set(rows) == expected, "incomplete comparison")
    for (s, _, _), row in rows.items():
        cap.require(row["tone"] == cap.SUBJECTS[s][1], "wrong palette")
    return rows


def spread(out, report):
    """One row per measure, region, lamp and palette, including missing widths."""
    grouped = defaultdict(list)
    for row in report["views"]:
        region = row["region"]
        for key, x in numbers(row, report["reference"][region]):
            grouped[region, row["light"], row["tone"], key].append(x)
    with (out / "spread.csv").open("x", encoding="utf8", newline="") as dest:
        writer = csv.writer(dest)
        writer.writerow(["region", "light", "tone", "measure", "measured", "total",
                         "min", "median", "max", "population_sd"])
        for key, group in sorted(grouped.items()):
            valid = [x for x in group if x is not None]
            stats = [min(valid), np.median(valid), max(valid), np.std(valid)] if valid else [None]*4
            writer.writerow([*key, len(valid), len(group), *stats])


def largest(report):
    """Rank the largest scale for each region; keep a single place per region."""
    shots = defaultdict(list)
    for row in report["views"]:
        for band in row["studio_reference"]["bands"]:
            shots[row["region"], row["light"], band["step_px"]].append((row["inspect"], band))
    gaps = {}
    for (region, light, step), group in shots.items():
        bands = [x[1] for x in group]
        value = float(np.median([b["sliced_w1"] for b in bands]))
        if region in gaps and gaps[region]["sliced_w1"] >= value:
            continue
        axes = np.median([b["axis_w1"] for b in bands], axis=0)
        candidates = Counter(x[0] for x in group)
        gaps[region] = dict(region=region, light=light, step_px=step, n=len(group),
                            sliced_w1=value, direction_deg=metrics.AXES_DEG[int(np.argmax(axes))],
                            axis_w1=float(axes.max()), inspect=dict(candidates),
                            contrast_gap=float(np.median([b["signed_contrast_gap"] for b in bands])))
    return sorted(gaps.values(), key=lambda item: -item["sliced_w1"])[:5]


def deltas(previous, report):
    cap.require(previous["protocol"] == report["protocol"], "different scoring or rendering protocol")
    left, right = index(previous), index(report)
    result = []
    for key in sorted(left):
        def values(row):
            return dict(numbers(row, report["reference"][row["region"]]))
        a, b = values(left[key]), values(right[key])
        result.append(dict(subject=key[0], region=key[1], light=key[2], tone=right[key]["tone"],
                           changes={k: difference(b[k], a[k]) for k in a}))
    return result


def summary(out, report, changes):
    directions = {0: "horizontal", 90: "vertical", 45: "down-right", -45: "up-right"}
    with (out / "gaps.txt").open("x", encoding="utf8") as file:
        print("Five largest regional gaps across six synthetic adults", file=file)
        print("Each row uses the lamp and scale with the largest median distance.", file=file)
        print("Directions follow brightness changes. Scale is in pixels of the 160 px comparison.", file=file)
        print("The standing view compares outlines only. Inspection suggestions are provisional.\n", file=file)
        for row in report["largest"]:
            bigger = "higher" if row["contrast_gap"] >= 0 else "lower"
            inspect = ", ".join(f"{k} ({v}/{row['n']})" for k, v in sorted(row["inspect"].items()))
            print(f"{row['region'].title()} under {row['light']} at {row['step_px']} px. "
                  f"Distance {row['sliced_w1']:.3f}. Contrast is {abs(row['contrast_gap']):.2f} L* {bigger}. "
                  f"The largest brightness gap is {directions[row['direction_deg']]} "
                  f"({row['axis_w1']:.2f} L*). Inspect {inspect}.", file=file)
        if changes:
            print("\nChange from the earlier revision by palette and region. "
                  "Lower distance means closer distributions.", file=file)
            groups = defaultdict(list)
            for row in changes:
                groups[row["tone"], row["region"]].append(row["changes"]["studio_reference_sliced_w1"])
            for (tone, region), group in sorted(groups.items()):
                print(f"{tone} {region} {np.median(group):+.3f} median, "
                      f"{sum(x < 0 for x in group)}/{len(group)} closer.", file=file)


def protocol(bundle, folder, log):
    scripts = [Path(__file__), Path(metrics.__file__), Path(cap.__file__),
               Path(__file__).with_name("appearance_pathtrace.py"),
               Path(__file__).with_name("study_appearance.py"), Path(__file__).with_name("study_command.py"),
               Path(__file__).with_name("check_face.py")]
    versions = sorted({r["version"] for row in log["checks"]
                       if row["name"] == "offline comparison" for r in row["reports"]})
    cap.require(len(versions) == 1, "inconsistent offline versions")
    return dict(scripts={p.name: cap.digest(p) for p in scripts},
                renderer={r["part"]: r["renderer"] for r in bundle["checks"]},
                blender=versions[0], numpy=np.__version__, pillow=PIL.__version__, python=sys.version,
                reference_sha256=cap.digest(folder / "manifest.json"), spectra_sha256=metrics.DATA,
                scales_px=list(metrics.SCALES), directions_deg=list(metrics.AXES_DEG),
                size_px=metrics.SIDE, channels=["L*", "a*", "b*"],
                projections=metrics.projections().tolist(), diagnostic_samples=96,
                patch=metrics.WINDOW, skin=metrics.SKIN)


def previous_report(path):
    receipt = json.loads((path / "study.json").read_bytes())
    source = path / "scores.json"
    cap.require(receipt["exit_status"] == 0 and receipt["mode"] == "comparison"
                and cap.digest(source) == receipt["products"]["scores.json"], "failed or changed prior run")
    return json.loads(source.read_bytes())


def evaluate(root, out, frames, bundle, folder, blender, cache, jobs, command, log, against):
    references = metrics.references(folder)
    spectra = metrics.reflectance(folder)
    tests = metrics.controls(references["eye"], references["ear"])
    print("reference controls", json.dumps(tests, sort_keys=True), flush=True)
    log["checks"].append(dict(name="reference and sensitivity", exit_status=0, measurements=tests,
                              spectra=len(spectra), reference_regions=len(references)))
    log.update(offline=str(cache), exposures=str(root), camera_tolerance_m=cap.DISTANCE_M)
    metrics.diagnostics(root, cache, blender, jobs, command, log)
    report = dict(assets=bundle["assets"], program=bundle["program"], photographic_acceptance=False,
                  protocol=protocol(bundle, folder, log), sensitivity=tests, views=[], lamp_pairs=[],
                  reference={k: metrics.describe(v, k) for k, v in references.items()},
                  d65=dict(n=len(spectra), percentiles=[5, 50, 95],
                           lab=np.percentile(spectra, [5, 50, 95], axis=0).tolist()))
    # Normalize JSON tuples before comparing with a previous on-disk protocol.
    report["protocol"] = json.loads(json.dumps(report["protocol"], allow_nan=False))
    previous = previous_report(against) if against else None
    if previous:
        cap.require(previous["protocol"] == report["protocol"], "different scoring or rendering protocol")

    def score(key):
        subject, region = key
        check = dict(name="score", subject=subject, region=region, exit_status=1)
        try:
            rows, lamps = pair(root, cache, frames, subject, region, targets[region], spectra)
            check.update(exit_status=0, distances={r["light"]: r["studio_reference"]["sliced_w1"] for r in rows})
        except Exception as exc:
            check["failure"] = str(exc)
            rows, lamps = [], None
        print(subject, region, check.get("failure", check.get("distances")), flush=True)
        return check, rows, lamps

    targets = {k: levels(v) for k, v in references.items()}
    with ThreadPoolExecutor(max_workers=jobs) as pool:
        for check, rows, lamps in pool.map(score, [(s, r) for s in cap.SUBJECTS for r in cap.SHOTS]):
            log["checks"].append(check)
            report["views"].extend(rows)
            report["lamp_pairs"].append(lamps)
    index(report)
    report["largest"] = largest(report)
    products = ["scores.json", "spread.csv", "gaps.txt", *(light+".png" for light in cap.LIGHTS)]
    changes = None
    if previous:
        changes = deltas(previous, report)
        cap.receipt(out / "deltas.json", dict(before=previous["assets"], after=report["assets"],
                                              baseline_sha256=cap.digest(against / "scores.json"),
                                              paired=changes))
        products.append("deltas.json")
    spread(out, report)
    summary(out, report, changes)
    cap.receipt(out / "scores.json", report)
    log["products"] = {name: cap.digest(out / name) for name in products}
    log["checks"].append(dict(name="paired views", count=len(report["views"]),
                              lamp_pairs=len(report["lamp_pairs"]), exit_status=0))
    print("complete", len(report["views"]), "views", len(report["lamp_pairs"]), "light pairs", flush=True)
