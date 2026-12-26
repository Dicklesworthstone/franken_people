"""Compare the leg muscles with published moment arms and joint strength.

python3 scripts/check_muscles.py PROGRAM DATA OUT

DATA is the folder with S3_Datasets.mat of Chen and Franklin, Ann Biomed Eng
2025;53(8):1757-1776 (CC BY 4.0), from https://doi.org/10.6084/m9.figshare.26018563.
OUT receives the raw reports, overlays, a coverage table and report.json.

The run fails when a report contradicts itself: a moment arm that is not the
slope of the line length, a force that muscle and tendon do not share, a joint
moment that is not the sum of its muscles, or a number without a source.
Values outside the published ranges are listed and never hidden, but they do
not fail the run. The published adults are not these synthetic people. Fewer
than three records make no range. Those comparisons are listed as differences.
"""
from concurrent.futures import ThreadPoolExecutor
from hashlib import sha256
from html import escape
import json
from math import cos, hypot, radians, sin
from pathlib import Path
from statistics import median
import subprocess
import sys

import numpy as np
from scipy.io import loadmat

DATA_SHA256 = "90df32956a923c9ac0e93c57736efa5a952a251ece750807b138b107464c9804"
# Each body with the published group whose strength it is compared with.
BODIES = {
    "man": ("26y man 177cm 74kg", "YM"),
    "woman": ("26y woman 165cm 60kg", "YF"),
    "boy": ("8y boy 128cm 26kg", None),
}
# Sweeps for the moment arms, and those in the usual postures of strength tests.
ARMS = {"hip": "0:90:1", "knee": "1:120:1", "ankle": "-30:20:1"}
STRENGTH = {
    "hip": ("0:90:5", ["knee=90"]),
    "knee": ("0:120:5", ["hip=80"]),
    "ankle": ("-30:20:5", []),
}
ACTIONS = {
    ("hip", "flexion"): "Hip flexion", ("hip", "extension"): "Hip extension",
    ("knee", "flexion"): "Knee flexion", ("knee", "extension"): "Knee extension",
    ("ankle", "dorsiflexion"): "Ankle dorsiflexion",
    ("ankle", "plantarflexion"): "Ankle plantarflexion",
}
DOF = {
    "hip": "Hip extension(-)/flexion(+)",
    "knee": "Knee extension(-)/flexion(+)",
    "ankle": "Ankle plantar(-)/dorsi(+)flexion",
}
PATELLAR, ACHILLES = "Patellar tendon", "Achilles tendon"
# Names in the published records. Whole tendons stand for every muscle that pulls on them.
NAMES = {
    "GLUTEUS_MAXIMUS": ["Gluteus maximus"],
    "GLUTEUS_MEDIUS": ["Gluteus medius"],
    "TENSOR_FASCIAE_LATAE": ["Tensor fasciae latae"],
    "GRACILIS": ["Gracilis"],
    "SARTORIUS": ["Sartorius"],
    "RECTUS_FEMORIS": ["Rectus femoris", PATELLAR],
    "VASTUS_LATERALIS": ["Vastus lateralis", PATELLAR],
    "VASTUS_MEDIALIS": ["Vastus medialis", PATELLAR],
    "VASTUS_INTERMEDIUS": ["Vastus intermedius", PATELLAR],
    "BICEPS_FEMORIS_LONG_HEAD": ["Biceps femoris (long)", "Biceps femoris"],
    "BICEPS_FEMORIS_SHORT_HEAD": ["Biceps femoris (short)", "Biceps femoris"],
    "SEMITENDINOSUS": ["Semitendinosus"],
    "SEMIMEMBRANOSUS": ["Semimembranosus"],
    "POPLITEUS": ["Popliteus"],
    "GASTROCNEMIUS_MEDIAL_HEAD": ["Gastrocnemius medialis", "Gastrocnemius", ACHILLES],
    "GASTROCNEMIUS_LATERAL_HEAD": ["Gastrocnemius lateralis", "Gastrocnemius", ACHILLES],
    "SOLEUS": ["Soleus", ACHILLES],
    "TIBIALIS_ANTERIOR": ["Tibialis anterior"],
    "TIBIALIS_POSTERIOR": ["Tibialis posterior"],
    "FIBULARIS_LONGUS": ["Peroneus longus"],
    "FIBULARIS_BREVIS": ["Peroneus brevis"],
    "EXTENSOR_DIGITORUM_LONGUS": ["Extensor digitorum longus"],
    "FLEXOR_DIGITORUM_LONGUS": ["Flexor digitorum longus"],
    "FLEXOR_HALLUCIS_LONGUS": ["Flexor hallucis longus"],
}
# What the table gives for each muscle, with the unit in the name.
VALUES = ["fibre_cm", "sarcomere_um", "pennation_deg", "area_cm2", "volume_cm3"]


def invoke(program, who, sweep, edits=()):
    command = [str(program), "muscles", who, "--sweep", sweep, "--json"]
    for edit in edits:
        command += ["--set", edit]
    run = subprocess.run(command, capture_output=True, text=True, check=False)
    if run.returncode:
        raise SystemExit(f"{command} exits {run.returncode}: {run.stdout}{run.stderr}")
    return json.loads(run.stdout)["data"]


# --- What a report must satisfy by itself -----------------------------------

def check_table(data):
    """Every number names a source that the report lists. Return the coverage."""
    known = {s["id"]: s for s in data["sources"]}
    assert all(s["url"].startswith("https://doi.org/") and s["sample"] for s in known.values())
    rows = {}
    for muscle in data["table"]:
        for key in VALUES:
            value = muscle[key]
            if value is not None:
                assert value["source"] in known, f"{muscle['id']} {key} has no source"
                assert value["mean"] > 0, f"{muscle['id']} {key} is not positive"
        rows[muscle["id"]] = {key: muscle[key] for key in VALUES}
    return rows


def check_slopes(data):
    """Virtual work: the moment arm is how much the line shortens per radian."""
    joint = data["sweep"]["joint"]
    samples = data["sweep"]["samples"]
    worst = compared = 0
    for before, at, after in zip(samples, samples[1:], samples[2:]):
        turn = radians(after["angle_deg"] - before["angle_deg"])
        rows = zip(*(s["legs"]["muscles"] for s in (before, at, after)), strict=True)
        for a, m, b in rows:
            slope = (a["path_m"] - b["path_m"]) / turn
            arm = m["moment_arm_m"][joint]
            off = abs((arm or 0.) - slope)
            assert off < max(0.01 * abs(slope), 5e-5), (
                f"{m['id']} at {joint} {at['angle_deg']}: arm {arm}, slope {slope}")
            if arm is not None:
                worst = max(worst, off)
                compared += 1
    assert compared, f"no muscle crosses the {joint}"
    return {"compared": compared, "largest_difference_mm": 1000 * worst}


def check_forces(data):
    """Muscle, tendon and joint moments must agree in every sample."""
    pennation = {m["id"]: m["pennation_deg"] for m in data["table"]}
    joint = data["sweep"]["joint"]
    counted = 0
    for sample in data["sweep"]["samples"]:
        legs = sample["legs"]
        sums = {}
        for m in legs["muscles"]:
            c = m["capacity"]
            name = f"{m['id']} at {joint} {sample['angle_deg']}"
            assert (c is None) == bool(m["missing"]), f"{name} hides a missing value"
            if c is None:
                continue
            if c["reach"] == "pulls":
                angle = radians(pennation[m["id"]]["mean"])
                fibre = c["sarcomere_um"] / 2.7 * c["optimal_fibre_m"]
                depth = c["optimal_fibre_m"] * sin(angle)
                along = (fibre * fibre - depth * depth) ** 0.5
                tendon = c["tendon_slack_m"] * (1 + c["tendon_strain"])
                assert abs(along + tendon - m["path_m"]) < 1e-6, f"{name} does not fill its line"
                most = data["tension_pa"] * c["area_m2"]
                muscle = most * overlap(c["sarcomere_um"]) * along / fibre / cos(angle)
                x = c["tendon_strain"] / 0.033
                pull = most * (4 / 3 * x * x if x < 0.5 else 4 / 3 * x - 1 / 3)
                assert abs(muscle - c["force_n"]) < 1e-3 * most, f"{name}: muscle {muscle} N"
                assert abs(pull - c["force_n"]) < 1e-3 * most, f"{name}: tendon {pull} N"
                counted += 1
            else:
                assert c["force_n"] == 0, f"{name} pulls while {c['reach']}"
            for where, arm in m["moment_arm_m"].items():
                if arm is not None:
                    key = m["side"], where, arm > 0
                    sums[key] = sums.get(key, 0) + abs(arm) * c["force_n"]
        for e in legs["greatest_moments"]:
            up = e["action"] in ("flexion", "dorsiflexion")
            total = sums.get((e["side"], e["joint"], up), 0)
            assert abs(total - e["moment_nm"]) < 1e-6 * max(1, total), (
                f"{e['joint']} {e['action']} is not the sum of its muscles")
    return counted


def overlap(um):
    """Share of the greatest force. Slopes and plateau of human fibres, see docs/muscles.md."""
    return float(np.interp(um, [1.27, 1.67, 2.64, 2.81, 4.733], [0, 0.5926, 1, 1, 0]))


# --- Published records ------------------------------------------------------

def curves(value):
    """A record holds one curve or several: angle, angle of the neighbouring joint, value.

    Some studies kept the joint still and moved its neighbour. Each posture of
    the neighbour is then a curve of its own, often with a single point.
    """
    for c in value.ravel() if value.dtype == object else [value]:
        c = np.asarray(c, float).reshape(3, -1)
        other = np.round(c[1], 1)
        repeats = len(np.unique(c[0])) < len(c[0])
        for part in [other == o for o in np.unique(other)] if repeats else [slice(None)]:
            order = np.argsort(c[0][part], kind="stable")
            yield c[0][part][order], c[2][part][order]


def published(folder):
    path = folder / "S3_Datasets.mat"
    assert sha256(path.read_bytes()).hexdigest() == DATA_SHA256, "unexpected data file"
    data = loadmat(path, squeeze_me=True, struct_as_record=False)
    arms, moments = {}, {}
    for d in data["dataset_momentArm"]:
        arms.setdefault((str(d.primaryDoF), str(d.measureObject)), []).extend(curves(d.measureValue))
    for d in data["dataset_isometric_passive"]:
        group = str(d.subjectType)
        # Young, and not trained athletes.
        if str(d.measurement).startswith("Iso") and not group.endswith("P"):
            for angle, value in curves(d.measureValue):
                key = str(d.measureObject), group[:2]
                moments.setdefault(key, []).append((angle, np.abs(value)))
    return arms, moments


def spread(records, at):
    """Lowest, middle and highest record at an angle. Records are never extended."""
    values = [float(np.interp(at, a, v)) for a, v in records if a[0] - 1e-6 <= at <= a[-1] + 1e-6]
    if values:
        return min(values), median(values), max(values), len(values)
    return None


def arm_records(arms, joint, muscle):
    return [r for name in NAMES.get(muscle, []) for r in arms.get((DOF[joint], name), [])]


def compare(line, records, every):
    """Rows of angle, ours, and the published spread at every n-th angle."""
    rows = []
    for angle, ours in line[::every]:
        low_mid_high = spread(records, angle)
        if low_mid_high:
            low, mid, high, n = low_mid_high
            rows.append({"angle_deg": angle, "ours": ours, "low": low, "middle": mid, "high": high,
                         "records": n, "from_middle": ours - mid,
                         "inside": low <= ours <= high if n >= 3 else None})
    return rows


def describe(rows):
    """Angle, our value, and the published range or the middle of too few records."""
    text = []
    for r in rows:
        known = f"{r['low']:.0f}..{r['high']:.0f}" if r["records"] >= 3 else f"{r['middle']:.0f}"
        text.append(f"{r['angle_deg']:g}°:{r['ours']:.0f} ({known}, {r['records']})")
    return " ".join(text)


def left_arms(data, joint):
    lines = {}
    for s in data["sweep"]["samples"]:
        for m in s["legs"]["muscles"]:
            arm = m["moment_arm_m"][joint]
            if m["side"] == "left" and arm is not None:
                lines.setdefault(m["id"], []).append((s["angle_deg"], 1000 * arm))
    return lines


def left_moments(data, joint, action):
    return [(s["angle_deg"], e["moment_nm"]) for s in data["sweep"]["samples"]
            for e in s["legs"]["greatest_moments"]
            if (e["side"], e["joint"], e["action"]) == ("left", joint, action)]


# --- Overlays ---------------------------------------------------------------

INK, SOFT, GRID, RECORD = "#191919", "#666666", "#e6e6e6", "#b9b9b9"
COLOUR = {"man": "#257de0", "woman": "#f47230", "boy": "#00b894"}
PANEL_W, PANEL_H, LEFT, TOP, GAP_X, GAP_Y = 250, 150, 64, 136, 62, 64


def ticks(low, high, about=4):
    raw = (high - low) / about
    unit = 10 ** np.floor(np.log10(raw))
    step = next(k * unit for k in (1, 2, 5, 10) if k * unit >= raw)
    return [float(t) for t in np.arange(np.ceil(low / step), np.floor(high / step) + 1) * step]


def overlay(path, title, unit, panels, shared):
    """Small multiples: published records in grey, our three bodies in colour."""
    columns = min(4, len(panels))
    rows = -(-len(panels) // columns)
    width = LEFT + columns * (PANEL_W + GAP_X)
    height = TOP + rows * (PANEL_H + GAP_Y)
    out = [f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {width} {height}" '
           f'width="{width}" height="{height}" font-family="Helvetica, Arial, sans-serif" font-size="12">',
           f'<rect width="{width}" height="{height}" fill="#ffffff"/>',
           f'<text x="{LEFT}" y="34" font-size="19" font-weight="600" fill="{INK}">{escape(title)}</text>']
    x = LEFT
    for name, colour in [("published record", RECORD), *COLOUR.items()]:
        text = name if name not in BODIES else BODIES[name][0]
        wide = 1.2 if name not in BODIES else 2.5
        out.append(f'<line x1="{x}" x2="{x + 24}" y1="62" y2="62" stroke="{colour}" stroke-width="{wide}"/>'
                   f'<text x="{x + 31}" y="66" fill="{SOFT}">{escape(text)}</text>')
        x += 60 + 6.6 * len(text)
    def reach(items):
        values = [v for _, records, lines in items for line in [*records, *lines.values()]
                  for v in np.asarray(line[1], float)]
        return min(0, *values), max(0, *values)
    common = reach(panels)
    for i, panel in enumerate(panels):
        name, records, lines = panel
        x0 = LEFT + i % columns * (PANEL_W + GAP_X)
        y0 = TOP + i // columns * (PANEL_H + GAP_Y)
        low, high = common if shared else reach([panel])
        margin = 0.05 * (high - low)
        low, high = low - margin * (low < 0), high + margin
        angles = [a for line in lines.values() for a in line[0]]
        first, last = min(angles), max(angles)
        def sx(a):
            return x0 + (a - first) / (last - first) * PANEL_W
        def sy(v):
            return y0 + (high - v) / (high - low) * PANEL_H
        out.append(f'<text x="{x0}" y="{y0 - 12}" font-size="13" font-weight="600" fill="{INK}">{escape(name)}</text>')
        for t in ticks(low, high):
            out.append(f'<line x1="{x0}" x2="{x0 + PANEL_W}" y1="{sy(t):.1f}" y2="{sy(t):.1f}" '
                       f'stroke="{SOFT if t == 0 else GRID}" stroke-width="{0.8 if t == 0 else 1}"/>'
                       f'<text x="{x0 - 7}" y="{sy(t) + 4:.1f}" text-anchor="end" fill="{SOFT}">{t:g}</text>')
        for t in ticks(first, last):
            out.append(f'<text x="{sx(t):.1f}" y="{y0 + PANEL_H + 17}" text-anchor="middle" fill="{SOFT}">{t:g}°</text>')
        out.append(f'<clipPath id="p{i}"><rect x="{x0}" y="{y0}" width="{PANEL_W}" height="{PANEL_H}"/></clipPath>'
                   f'<g clip-path="url(#p{i})" fill="none" stroke-linejoin="round" stroke-linecap="round">')
        for a, v in records:
            points = " ".join(f"{sx(p):.1f},{sy(q):.1f}" for p, q in zip(a, v))
            if len(a) == 1:
                x, y = points.split(",")
                out.append(f'<circle cx="{x}" cy="{y}" r="2" fill="{RECORD}"/>')
            else:
                out.append(f'<polyline points="{points}" stroke="{RECORD}" stroke-width="1"/>')
        for who, (a, v) in lines.items():
            points = " ".join(f"{sx(p):.1f},{sy(q):.1f}" for p, q in zip(a, v))
            out.append(f'<polyline points="{points}" stroke="{COLOUR[who]}" stroke-width="2">'
                       f'<title>{escape(BODIES[who][0])}</title></polyline>')
        out.append("</g>")
        if not records:
            out.append(f'<text x="{x0 + PANEL_W}" y="{y0 - 12}" text-anchor="end" fill="{SOFT}">no published record</text>')
    out.append(f'<text x="{LEFT}" y="{88}" fill="{SOFT}">{escape(unit)}</text></svg>')
    path.write_text("\n".join(out), encoding="utf8")


def coverage(path, rows, not_drawn):
    head = ["Muscle", "Fibre cm", "Sarcomere µm", "Angle °", "Area cm²", "Living volume cm³"]
    text = [" | ".join(head), " | ".join("---" for _ in head)]
    found = 0
    for name, values in rows.items():
        cells = []
        for key in VALUES:
            v = values[key]
            found += v is not None
            sd = "" if v is None or v["sd"] is None else f" ± {v['sd']:g}"
            cells.append("missing" if v is None else f"{v['mean']:g}{sd}")
        text.append(" | ".join([name.capitalize().replace("_", " "), *cells]))
    lines = [f"| {t} |" for t in text]
    total = len(rows) * len(VALUES)
    lines += ["", f"{found} of {total} values found. Not drawn: {', '.join(not_drawn)}.", ""]
    path.write_text("\n".join(lines), encoding="utf8")
    return {"found": found, "of": total}


def main():
    program, folder, out = map(Path, sys.argv[1:])
    arms, moments = published(folder)
    out.mkdir(parents=True, exist_ok=False)
    jobs = {}
    with ThreadPoolExecutor(6) as pool:
        for body, (who, _) in BODIES.items():
            for joint, span in ARMS.items():
                jobs[body, joint, "arms"] = pool.submit(invoke, program, who, f"{joint}={span}")
            for joint, (span, edits) in STRENGTH.items():
                jobs[body, joint, "strength"] = pool.submit(invoke, program, who, f"{joint}={span}", edits)
        reports = {key: job.result() for key, job in jobs.items()}
    result = {
        "replay": ["python3", *sys.argv],
        "program_sha256": sha256(program.read_bytes()).hexdigest(),
        "data_sha256": DATA_SHA256,
        "units": {"moment_arm": "mm", "moment": "N m", "angle": "deg"},
        "bodies": {}, "arms": {}, "strength": {},
    }
    for (body, joint, kind), data in reports.items():
        (out / f"{body}-{joint}-{kind}.json").write_text(json.dumps(data), encoding="utf8")
        entry = result["bodies"].setdefault(body, {"request": BODIES[body][0], "id": data["id"]})
        rows = check_table(data)
        if kind == "arms":
            entry[f"{joint}_slopes"] = check_slopes(data)
        entry[f"{joint}_{kind}_forces"] = check_forces(data)
    result["coverage"] = coverage(out / "coverage.md", rows, data["not_drawn"])

    for joint in ARMS:
        lines = {body: left_arms(reports[body, joint, "arms"], joint) for body in BODIES}
        panels = []
        for muscle in lines["man"]:
            records = arm_records(arms, joint, muscle)
            for body, (_, group) in BODIES.items():
                # The records are of adults, so a child is drawn and not judged.
                if group:
                    result["arms"][f"{body} {joint} {muscle}"] = compare(lines[body][muscle], records, 10)
            panels.append((muscle.capitalize().replace("_", " "), records,
                           {b: tuple(zip(*lines[b][muscle])) for b in BODIES}))
        overlay(out / f"arms-{joint}.svg", f"Moment arms at the {joint}",
                "Millimetres. Positive bends the hip and knee and lifts the foot.", panels, True)
    panels = []
    for (joint, action), name in ACTIONS.items():
        lines = {b: left_moments(reports[b, joint, "strength"], joint, action) for b in BODIES}
        records = moments.get((name, "YM"), []) + moments.get((name, "YF"), [])
        for body, (_, group) in BODIES.items():
            if group:
                result["strength"][f"{body} {name}"] = compare(lines[body], moments.get((name, group), []), 2)
        panels.append((name, records, {b: tuple(zip(*lines[b])) for b in BODIES}))
    overlay(out / "strength.svg", "Greatest joint moment while holding still",
            "Newton metres. Records are of young adults who were not trained athletes.", panels, False)

    for kind in ("arms", "strength"):
        rows = [r for found in result[kind].values() for r in found]
        judged = [r for r in rows if r["records"] >= 3]
        result[f"{kind}_inside"] = {"inside": sum(r["inside"] for r in judged), "of": len(judged),
                                    "too_few_records": len(rows) - len(judged)}
    result["not_compared"] = [k for kind in ("arms", "strength") for k, found in result[kind].items() if not found]
    (out / "report.json").write_text(json.dumps(result, indent=1), encoding="utf8")
    summary = "bodies", "coverage", "arms_inside", "strength_inside", "not_compared"
    print(json.dumps({k: result[k] for k in summary}, indent=1))
    for what, found in {**result["arms"], **result["strength"]}.items():
        for word, inside in (("outside", False), ("few records", None)):
            rows = [r for r in found if r["inside"] is inside]
            if rows:
                print(word, what, describe(rows))


if __name__ == "__main__":
    main()
