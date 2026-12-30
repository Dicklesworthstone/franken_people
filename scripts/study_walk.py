"""Replay the six adult walks at matched Froude numbers and log every key.

python3 -B scripts/study_walk.py --people target/release/people NEW_DIR
"""
import argparse
import json
import math
from pathlib import Path
import sys

from study_command import ROOT, digest, run
from study_files import matches, read, store

PEOPLE = {
    "man": ["--example", "man"],
    "woman": ["--example", "woman"],
    "muscular": ["--example", "muscular"],
    "tall": ["30y man 195cm 95kg"],
    "short": ["24y woman 150cm 50kg"],
    "older": ["70y woman 158cm 62kg"],
}
SPEEDS = {"slow": .095, "level": .184, "fast": .299}


def study(people, directory):
    directory.mkdir()
    checker = ROOT/"scripts/check_walk.py"
    controls = ROOT/"scripts/test_walk.py"
    sources = [people, ROOT/"assets/body.fpsolid", checker, controls, Path(__file__)]
    hashes = {str(path): digest(path) for path in sources}
    store(directory/"inputs.json", hashes)

    def animate(person, tag, seconds, fps, *speed):
        path = directory/f"{person}-{tag}.glb"
        log = run(path.with_suffix(".json"), people, "animate", *PEOPLE[person],
                  "--motion", "walk", "--seconds", seconds, "--fps", fps,
                  *speed, "--json", "-o", path)
        data = read(log)["data"]
        assert data["playback"]["samples"] == round(seconds*fps)+1
        return path, data["gait"]

    clips, level = [], []
    for name in PEOPLE:
        # v / sqrt(Fr) = sqrt(g L). Ask the fitted walk for its own leg length.
        _, probe = animate(name, "leg", 1, 30)
        for rate, froude in SPEEDS.items():
            speed = probe["speed_m_s"]*math.sqrt(froude/probe["froude"])
            path, gait = animate(name, rate, 3.6, 70, "--speed", f"{speed:.4f}")
            assert abs(gait["speed_m_s"]-speed) <= .00005, path
            clips.append(path)
            if rate == "level":
                level.append(path)
    run(directory/"controls.log", sys.executable, "-B", controls, *level)
    log = run(directory/"clearance.jsonl", sys.executable, "-Bu", checker, *clips)
    with log.open() as data:
        for path, line in zip(clips, data, strict=True):
            try:
                row = json.loads(line)
            except ValueError as error:
                raise ValueError(f"invalid clearance log for {path.name}") from error
            assert row["file"] == path.name and matches(path, row["sha256"]), path
            assert row["passed"] and len(row["keys"]) == 253, path
            print(path.name, "minima in mm", {k: round(1000*v, 4) for k, v in row["minimum_m"].items()})
    assert hashes == {str(path): digest(path) for path in sources}, "inputs changed during study"


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--people", type=Path, required=True)
    parser.add_argument("directory", type=Path)
    args = parser.parse_args()
    if not __debug__:
        parser.error("run with Python assertions enabled")
    study(args.people.resolve(strict=True), args.directory.resolve())
