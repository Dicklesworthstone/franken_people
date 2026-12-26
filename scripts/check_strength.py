"""Compare the joint strengths with tests that the table was not made from.

python3 scripts/check_strength.py PROGRAM DATA OUT

DATA is the folder with S3_Datasets.mat, see scripts/check_muscles.py. OUT
receives the raw reports, a drawing and report.json.

Two studies stand against the leg curves, which come from Anderson 2007:

- Frey-Law 2012 tested the knees of other people at five angles and six speeds.
  The run fails when a mean lies further from ours than both standard
  deviations together.
- Chen and Franklin 2025 collected still tests from many papers. Values outside
  their range are listed and do not fail the run, because the range of three
  small studies is no limit. Fewer than three records make no range.

The run also fails when a torque has no source or no spread, when an age that
nobody tested gets an answer, or when the comparison accepts flexion and
extension swapped.
"""
from concurrent.futures import ThreadPoolExecutor
from hashlib import sha256
import json
from pathlib import Path
import subprocess
import sys

import check_muscles as published

# Mean and deviation in N m, a row per speed. Tables 2 and 3 of Frey-Law et al., J Appl Biomech
# 2012;28(6):726-737. The captions of the two tables are swapped in the paper: the larger torques
# with their peak at 75 degrees are those of extension.
KNEE_WHO = {"man": "24y man 180.1cm 81.5kg", "woman": "23y woman 166.1cm 67.3kg"}
KNEE_DEG = [15, 35, 55, 75, 100]
KNEE_SPEEDS = [0, 60, 120, 180, 240, 300]
KNEE = {
    "man": {
        "knee_extension": [
            [(81.8, 23.2), (132.5, 35.7), (174.7, 47.3), (212.3, 80.7), (167.3, 65.3)],
            [(69.9, 17.8), (114.1, 30.9), (152.4, 41.6), (157.5, 45.6), (109.6, 45.1)],
            [(65, 17.6), (104.8, 25.9), (133.1, 30.3), (134.8, 33.3), (95, 34.6)],
            [(58, 20.1), (91.8, 25.8), (116.2, 29.1), (115.8, 29.5), (85.3, 31.4)],
            [(48.1, 17.7), (78.4, 25.8), (100.7, 29.7), (100.7, 28.9), (69.8, 31.1)],
            [(39.5, 17.4), (65.8, 24.8), (84.4, 28.4), (89.3, 29.1), (56.6, 29.7)],
        ],
        "knee_flexion": [
            [(103.5, 33.2), (95.2, 29.4), (94.4, 26.5), (88.8, 27), (71.5, 20.6)],
            [(66.6, 29.6), (75.7, 27), (73.8, 23.8), (67.1, 19.2), (52.8, 17.7)],
            [(60.5, 21.6), (68.5, 22.6), (67, 20.3), (62.1, 17.1), (46.6, 17.7)],
            [(51.1, 21.4), (59.8, 19.4), (58.7, 18.3), (54, 16.9), (38.7, 18.2)],
            [(47.7, 23.8), (56.6, 20.1), (53.6, 18.7), (46.9, 18.5), (31.6, 18.8)],
            [(39.9, 18.3), (49.5, 21), (45, 19.6), (38.3, 18.8), (27.5, 21.4)],
        ],
    },
    "woman": {
        "knee_extension": [
            [(60.6, 34.8), (96.8, 42.2), (122.8, 35.2), (144.2, 43.1), (104.7, 39)],
            [(48.6, 27.1), (79.4, 28.1), (103.9, 26), (104, 24.5), (76.7, 23.8)],
            [(46, 21.8), (74.6, 22.5), (94, 21.4), (92.6, 20.6), (66.6, 20)],
            [(38.6, 19.4), (63.6, 18.5), (81.3, 18.7), (81.8, 18.7), (59, 21.1)],
            [(34.9, 17.8), (55, 17), (70.4, 16), (72.1, 15.4), (51.5, 18.3)],
            [(27.1, 16.2), (45.7, 16.9), (60, 13.8), (64.4, 15.6), (44.7, 16)],
        ],
        "knee_flexion": [
            [(66, 22.4), (68.5, 20), (64.9, 20.4), (65.4, 22.2), (53.2, 22.5)],
            [(46.5, 13.8), (55.2, 13.6), (53.7, 15.1), (49.6, 16.8), (37.7, 19)],
            [(43.9, 11.7), (49.3, 12.2), (47.4, 12.9), (44, 14), (32.8, 16.3)],
            [(41.1, 14), (43.5, 11), (41.4, 11.3), (37.6, 13.3), (25.1, 16.2)],
            [(33.3, 12.2), (39.9, 10.7), (37.3, 10.3), (32.6, 12), (19, 13.2)],
            [(28.3, 14.8), (35.4, 11.2), (32.8, 9.8), (28.2, 12.8), (14.2, 10.8)],
        ],
    },
}
LEGS = {"man": "24y man 177cm 74kg", "woman": "24y woman 165cm 60kg"}
ACTIONS = {
    "hip_extension": ("Hip extension", 0, 90), "hip_flexion": ("Hip flexion", 0, 90),
    "knee_extension": ("Knee extension", 0, 105), "knee_flexion": ("Knee flexion", 0, 105),
    "ankle_plantarflexion": ("Ankle plantarflexion", -30, 25),
    "ankle_dorsiflexion": ("Ankle dorsiflexion", -30, 25),
}
REFUSED = [("3y boy 95cm 14kg", "knee_extension"), ("80y woman 160cm 60kg", "knee_extension"),
           ("50y man 178cm 80kg", "elbow_flexion"), ("30y man 178cm 80kg", "hip_abduction"),
           ("10y girl 139cm 33kg", "ankle_plantarflexion"), ("60y man 178cm 80kg", "trunk_extension")]
PEOPLE = ["5y girl 109cm 18kg", "12y boy 150cm 42kg", "22y woman 165cm 60kg", "40y man 178cm 80kg",
          "70y woman 160cm 62kg"]


def ask(program, who, *more):
    command = [str(program), "strength", who, *more, "--json"]
    return command, subprocess.run(command, capture_output=True, text=True, check=False)


def torques(program, who, *more):
    command, run = ask(program, who, *more)
    if run.returncode:
        raise SystemExit(f"{command} exits {run.returncode}: {run.stdout}{run.stderr}")
    return json.loads(run.stdout)["data"]


def knees(reports, swap=False):
    """Every knee test of the second study with our value and how far apart they are."""
    rows = []
    for body, data in reports.items():
        ours = {(t["action"], t["angle_deg"], t["speed_deg_s"]): t for t in data["torques"]}
        for action, table in KNEE[body].items():
            other = "knee_flexion" if action == "knee_extension" else "knee_extension"
            for speed, line in zip(KNEE_SPEEDS, table):
                for angle, (mean, sd) in zip(KNEE_DEG, line):
                    t = ours[other if swap else action, angle, speed]
                    apart = abs(t["torque_nm"] - mean) / (t["sd_nm"] + sd)
                    rows.append({"body": body, "action": action, "angle_deg": angle, "speed_deg_s": speed,
                                 "torque_nm": round(t["torque_nm"], 1), "sd_nm": round(t["sd_nm"], 1),
                                 "published_nm": mean, "published_sd_nm": sd, "apart": round(apart, 3)})
    return rows


def listed(data):
    """Rows that say too little: no source, no spread, or a torque that turns the wrong way."""
    known = {s["id"] for s in data["sources"]}
    return [t for t in data["torques"] if t["source"] not in known or not t["torque_nm"] >= 0
            or not (t["sd_nm"] > 0 or "few_move_this_fast" in t["assumes"])]


def main():
    program, folder, out = map(Path, sys.argv[1:])
    _, moments = published.published(folder)
    out.mkdir(parents=True, exist_ok=False)
    text = lambda values: ",".join(map(str, values))
    with ThreadPoolExecutor(6) as pool:
        knee = {body: pool.submit(torques, program, who, "--action", "knee_extension,knee_flexion",
                                  "--angle", text(KNEE_DEG), "--speed", text(KNEE_SPEEDS))
                for body, who in KNEE_WHO.items()}
        still = {(body, action): pool.submit(torques, program, who, "--action", action,
                                             "--angle", text(range(low, high + 1, 5)))
                 for body, who in LEGS.items() for action, (_, low, high) in ACTIONS.items()}
        whole = {who: pool.submit(torques, program, who, "--speed", "-60,0,120") for who in PEOPLE}
        refused = [(who, action, pool.submit(ask, program, who, "--action", action)) for who, action in REFUSED]
        knee, still, whole = ({k: job.result() for k, job in jobs.items()} for jobs in (knee, still, whole))
        refused = [(who, action, job.result()[1]) for who, action, job in refused]

    raw = {"knee": knee, "still": {" ".join(k): v for k, v in still.items()}, "people": whole}
    (out / "reports.json").write_text(json.dumps(raw), encoding="utf8")
    faults = [f"says too little: {t}" for data in [*knee.values(), *still.values(), *whole.values()] for t in listed(data)]
    rows = knees(knee)
    faults += [f"further apart than both spreads: {r}" for r in rows if r["apart"] > 1]
    swapped = sum(r["apart"] > 1 for r in knees(knee, swap=True))
    if not swapped:
        faults.append("the comparison accepts flexion and extension swapped")
    for who, action, run in refused:
        code = json.loads(run.stderr or "{}").get("error", {}).get("code")
        if run.returncode == 0 or code != "outside_model":
            faults.append(f"{who} {action} is not refused: exit {run.returncode}, {code}")

    legs, panels = {}, []
    for action, (name, _, _) in ACTIONS.items():
        lines = {}
        for body, group in (("man", "YM"), ("woman", "YF")):
            lines[body] = [(t["angle_deg"], t["torque_nm"]) for t in still[body, action]["torques"]]
            legs[f"{body} {name}"] = published.compare(lines[body], moments.get((name, group), []), 3)
        records = moments.get((name, "YM"), []) + moments.get((name, "YF"), [])
        panels.append((name, records, {b: tuple(zip(*line)) for b, line in lines.items()}))
    published.BODIES = {body: (who, None) for body, who in LEGS.items()}
    published.COLOUR = {body: published.COLOUR[body] for body in LEGS}
    published.overlay(out / "strength.svg", "Greatest joint torque while holding still",
                      "Newton metres. Records are of young adults who were not trained athletes.", panels, False)
    judged = [r for found in legs.values() for r in found if r["records"] >= 3]
    result = {
        "replay": ["python3", *sys.argv],
        "program": subprocess.run([str(program), "--version"], capture_output=True, text=True, check=True).stdout.strip(),
        "program_sha256": sha256(program.read_bytes()).hexdigest(), "data_sha256": published.DATA_SHA256,
        "units": {"torque": "N m", "angle": "deg", "speed": "deg/s", "apart": "share of both deviations together"},
        "knee_tests": {"compared": len(rows), "within_both_spreads": sum(r["apart"] <= 1 for r in rows),
                       "furthest": max(rows, key=lambda r: r["apart"]), "refused_when_swapped": swapped},
        "still_tests": {"compared": len(judged), "inside": sum(bool(r["inside"]) for r in judged),
                        "too_few_records": sum(map(len, legs.values())) - len(judged)},
        "torques_with_source_and_spread": sum(len(d["torques"]) for d in [*knee.values(), *still.values(), *whole.values()]),
        "ages_refused": len(refused), "faults": faults,
    }
    (out / "report.json").write_text(json.dumps({**result, "knee": rows, "legs": legs}, indent=1), encoding="utf8")
    print(json.dumps(result, indent=1))
    for what, found in legs.items():
        outside = [r for r in found if r["inside"] is False]
        if outside:
            print("outside", what, published.describe(outside))
    raise SystemExit(bool(faults))


if __name__ == "__main__":
    main()
