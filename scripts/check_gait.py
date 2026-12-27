"""Compare the walk of six adults at three speeds with the walking of measured people.

python3 scripts/check_gait.py PROGRAM OUT

`people loads --motion walk --against gait` scores 14 curves over the gait cycle: angles of pelvis,
hip, knee, ankle and foot, moments at the leg joints and the push of the ground. It also scores
step length and cadence, which agree within two standard deviations. The measured
groups walked slowly, at their own speed and fast. Each adult here walks at the same Froude number.
A curve agrees when at least 80% of the cycle lies within two standard deviations between people.

OUT receives the raw reports, a drawing for each speed and report.json. The exit status is 0 when
everything agrees, 1 when something does not, and 2 when a part did not run, a curve is missing, the
ground does not carry the body, or the program accepts what it cannot compare.
"""
from concurrent.futures import ThreadPoolExecutor
from hashlib import sha256
import json
from pathlib import Path
import subprocess
import sys

ADULTS = {
    "man": ["--example", "man"],
    "woman": ["--example", "woman"],
    "tall man": ["30y man 195cm 95kg"],
    "muscular": ["--example", "muscular"],
    "short woman": ["24y woman 150cm 50kg"],
    "old woman": ["70y woman 158cm 62kg"],
}
REFERENCE = Path(__file__).resolve().parent.parent / "crates/franken-people/src/gait/level.json"
# A clip holds 256 frames. Slow strides take 1.3 s, and the comparison needs 2.6 of them.
WALK = ["--motion", "walk", "--seconds", "3.6", "--fps", "70"]
REFUSED = {
    "a squat": ["--example", "man", "--motion", "squat", "--against", "gait"],
    "a walk of one second": ["--example", "man", "--motion", "walk", "--seconds", "1", "--fps", "100", "--against", "gait"],
    "a walk at 2.6 m/s": ["--example", "man", *WALK, "--speed", "2.6", "--against", "gait"],
}
G = 9.80665


def run(program, *more):
    done = subprocess.run([str(program), "loads", *more, "--json"], capture_output=True, text=True, timeout=900)
    try:
        said = json.loads(done.stdout or done.stderr)
    except json.JSONDecodeError:
        said = {"error": {"code": "no_json", "message": (done.stderr or done.stdout)[-300:]}}
    return done.returncode, said.get("data", said)


def walks(program, froude):
    """Scores of every adult at every speed. A walk that did not run leaves its message."""
    def leg(who):
        code, said = run(program, *who, "--motion", "walk", "--seconds", "1", "--fps", "30")
        if code:
            return said
        gait = said["gait"]
        return gait["speed_m_s"] ** 2 / G / gait["froude"]

    def one(job):
        who, speed = job
        if not isinstance(legs[who], float):
            return job, 1, legs[who]
        rate = (froude[speed] * G * legs[who]) ** .5
        return job, *run(program, *ADULTS[who], *WALK, "--speed", f"{rate:.4f}", "--against", "gait")

    with ThreadPoolExecutor(6) as pool:
        legs = dict(zip(ADULTS, pool.map(leg, ADULTS.values())))
        return {job: (code, said) for job, code, said in pool.map(one, [(w, s) for w in ADULTS for s in froude])}


def draw(path, title, scores):
    """One panel for each curve: grey for the measured people, blue for the walks of the model."""
    wide, tall, across = 250, 170, 5
    names = [c["curve"] for c in scores[0]["curves"]]
    percent = scores[0]["percent"]
    rows = -(-len(names) // across)
    out = [f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {across * wide + 20} {rows * tall + 76}" '
           'font-family="Helvetica,Arial,sans-serif" font-size="11" fill="#333">',
           '<rect width="100%" height="100%" fill="#fff"/>',
           f'<text x="16" y="24" font-size="16" fill="#111">{title}</text>',
           '<text x="16" y="42">Grey: mean and two standard deviations of measured people. Blue: six adults of the model. '
           'Across: percent of the cycle from heel strike.</text>']
    for n, name in enumerate(names):
        x0, y0 = 44 + n % across * wide, 74 + n // across * tall
        w, h = wide - 58, tall - 48
        found = [next(c for c in s["curves"] if c["curve"] == name) for s in scores]
        mean, sd = found[0]["mean"], found[0]["sd"]
        low = [m - 2 * s for m, s in zip(mean, sd)]
        high = [m + 2 * s for m, s in zip(mean, sd)]
        every = low + high + [v for c in found for v in c["walk"]]
        least, most = min(every), max(every)
        at = lambda p, v: f"{x0 + p / 100 * w:.1f},{y0 + (most - v) / (most - least) * h:.1f}"
        line = lambda values: " ".join(at(p, v) for p, v in zip(percent, values))
        band = line(high) + " " + " ".join(reversed(line(low).split()))
        agree = sum(c["agrees"] for c in found)
        out += [f'<text x="{x0}" y="{y0 - 6}" fill="#111">{name.replace("_", " ")}, {found[0]["unit"]}: {agree} of {len(found)}</text>',
                f'<polygon points="{band}" fill="#dcdcdc"/>',
                f'<polyline points="{line(mean)}" fill="none" stroke="#777" stroke-width="1.5"/>']
        if least < 0 < most:
            out.append(f'<polyline points="{at(0, 0)} {at(100, 0)}" stroke="#aaa" stroke-width=".6"/>')
        out += [f'<polyline points="{line(c["walk"])}" fill="none" stroke="#2a6fbb" stroke-width="1.1" opacity=".8"/>' for c in found]
        out += [f'<text x="{x0 - 4}" y="{y0 + 8}" text-anchor="end">{most:.3g}</text>',
                f'<text x="{x0 - 4}" y="{y0 + h}" text-anchor="end">{least:.2g}</text>',
                f'<text x="{x0}" y="{y0 + h + 13}">0</text><text x="{x0 + w}" y="{y0 + h + 13}" text-anchor="end">100</text>']
    path.write_text("\n".join(out) + "\n</svg>\n", encoding="utf8")


def main():
    program, out = Path(sys.argv[1]).resolve(), Path(sys.argv[2])
    out.mkdir(parents=True)
    reference = json.loads(REFERENCE.read_text(encoding="utf8"))
    froude = {name: group["froude"] for name, group in reference["speeds"].items()}
    found = walks(program, froude)
    (out / "reports.json").write_text(json.dumps({" ".join(k): v for k, v in found.items()}), encoding="utf8")
    broken, table, steps = [], [], []
    for (who, speed), (code, said) in found.items():
        score = said.get("against") if code == 0 else None
        if not score:
            broken.append(f"{who} {speed} did not run: {json.dumps(said.get('error', said))[:300]}")
            continue
        if score["missing"] or score["compared"] != len(reference["curves"]):
            broken.append(f"{who} {speed}: {score['compared']} curves compared, missing {score['missing']}")
        if len(score["steps"]) != 2:
            broken.append(f"{who} {speed}: {len(score['steps'])} of 2 step measures")
        steps += [{"who": who, "speed": speed, **s} for s in score["steps"]]
        up = next((c["walk"] for c in score["curves"] if c["curve"] == "force_up"), [0, 0])
        carried = 2 * sum(up[:-1]) / (len(up) - 1) / G
        if abs(carried - 1) > .03:
            broken.append(f"{who} {speed}: the ground carries {carried:.3f} of the weight")
        for c in score["curves"]:
            table.append({"who": who, "speed": speed, "speed_m_s": round(said["gait"]["speed_m_s"], 3),
                          **{k: v for k, v in c.items() if k not in ("walk", "mean", "sd", "positive")}})
    for speed in froude:
        bodies = {}
        for who in ADULTS:
            code, said = found[who, speed]
            if code == 0 and bodies.setdefault(said["id"], who) != who:
                broken.append(f"{who} and {bodies[said['id']]} are the same body, {speed}")
        scores = [said["against"] for (_, s), (code, said) in found.items() if s == speed and code == 0]
        if scores:
            draw(out / f"{speed}.svg", f"Walking, {speed}: Froude number {froude[speed]}", scores)
    refused = {}
    for what, args in REFUSED.items():
        code, said = run(program, *args)
        refused[what] = said.get("error", {}).get("code")
        if code == 0:
            broken.append(f"{what} is accepted")
    for name in reference["curves"]:
        rows = [r for r in table if r["curve"] == name]
        if not rows:
            continue
        line = f"{name:17s} agrees in {sum(r['agrees'] for r in rows):2d} of {len(rows)}, inside " + ", ".join(
            f"{speed} {sum(r['inside_percent'] for r in rows if r['speed'] == speed) / len(ADULTS):.0f}%" for speed in froude)
        swapped = [r for r in rows if "off_by_with_published_masses" in r]
        off = lambda rows, k: sum(r[k] for r in rows) / len(rows)
        line += f", off by {off(rows, 'off_by'):.3g} {rows[0]['unit']}"
        if swapped:
            line += f", with published masses {off(swapped, 'off_by_with_published_masses'):.3g}"
        print(line)
    for what in dict.fromkeys(s["what"] for s in steps):
        rows = [s for s in steps if s["what"] == what]
        print(f"{what}: agrees in {sum(s['agrees'] for s in rows)} of {len(rows)}, " + ", ".join(
            "{} {:.3g} against {:.3g} ± {:.2g}".format(speed, *(sum(s[k] for s in some) / len(some) for k in ("value", "mean", "sd")))
            for speed in froude if (some := [s for s in rows if s["speed"] == speed])))
    version = subprocess.run([str(program), "--version"], capture_output=True, text=True, timeout=60).stdout.strip()
    status = 2 if broken else int(any(not r["agrees"] for r in table + steps))
    result = {"replay": ["python3", *sys.argv], "program": version, "program_sha256": sha256(program.read_bytes()).hexdigest(),
              "reference_sha256": sha256(REFERENCE.read_bytes()).hexdigest(), "source": reference["source"], "data": reference["data"],
              "adults": ADULTS, "froude": froude, "agrees_from_percent": 80, "curves_compared": len(table),
              "curves_that_agree": sum(r["agrees"] for r in table), "refused": refused, "broken": broken, "exit": status, "steps": steps, "table": table}
    (out / "report.json").write_text(json.dumps(result, indent=1), encoding="utf8")
    print(f"{result['curves_that_agree']} of {len(table)} curves agree. Refused: {refused}. Report: {out / 'report.json'}")
    for text in broken:
        print("BROKEN", text)
    raise SystemExit(status)


if __name__ == "__main__":
    main()
