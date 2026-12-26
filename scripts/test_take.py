"""Damage the report and pictures of a take. scripts/take.py has to name each fault.

python3 scripts/test_take.py TAKE

TAKE is the folder of a take without faults. The script reads it and writes nothing into it.
"""
from copy import deepcopy
import json
from pathlib import Path
from shutil import copyfile
import sys
from tempfile import TemporaryDirectory

from PIL import Image, ImageDraw

from take import PARTS, difference, faults


def dropped(r):
    del r["parts"]["walk"]["frames"][7]


def repeated(r):
    frames = r["parts"]["turn"]["frames"]
    frames[9]["sha256"] = frames[8]["sha256"]


def early(r):
    r["parts"]["hand"]["frames"].pop()


def no_shadows(r):
    r["parts"]["portrait"]["frames"][3]["missing"] = ["shadows"]


def no_part(r):
    del r["parts"]["weight"]


def broken_part(r):
    r["parts"]["hand"] = {"error": "Model read failed"}


def broken_clip(r):
    r["clips"]["walk"]["error"] = "A walk needs one key per frame"


def drifting(r):
    r["clips"]["wait"]["motion"]["peak_left_foot_drift_m"] = .0021


def slipping(r):
    r["clips"]["walk"]["motion"]["peak_contact_slip_m_s"] = .1001 * r["clips"]["walk"]["gait"]["speed_m_s"]


def unmeasured(r):
    r["clips"]["walk"]["motion"]["peak_contact_slip_m_s"] = float("nan")


def short_video(r):
    r["video_frames"] -= 1


PLANTED = {
    dropped: ("walk: 47 frames", "walk: frame 7 comes"), repeated: ("turn: frame 9 repeats",), early: ("hand: 35 frames",),
    no_shadows: ("portrait: did not run: shadows",), no_part: ("weight: missing",), broken_part: ("hand: missing. Model",),
    broken_clip: ("clip walk: A walk",), drifting: ("wait: the left foot drifts by 2.1 mm",), slipping: ("walk: a foot on the ground slips",),
    unmeasured: ("walk: a foot on the ground slips",), short_video: ("the video holds",),
}


def main():
    folder = Path(sys.argv[1])
    sound = json.loads((folder / "report.json").read_text(encoding="utf8"))
    assert sound["fps"] == 24
    failed = [f"the sound take has faults: {faults(sound)}"] if faults(sound) else []
    for plant, wanted in PLANTED.items():
        bad = deepcopy(sound)
        plant(bad)
        found = faults(bad)
        missed = [w for w in wanted if not any(f.startswith(w) for f in found)]
        print(f"{plant.__name__}: {found}")
        if missed or len(found) != len(wanted):
            failed.append(f"{plant.__name__}: expected {wanted}")
    # A lock of hair cut out of the portrait must stand out against an equal take.
    with TemporaryDirectory() as where:
        other = Path(where)
        for name in PARTS:
            (other / name).mkdir()
            for path in sorted((folder / name).glob("*.png"))[::10]:
                copyfile(path, other / name / path.name)
        same = difference(sound, sound, folder, other, 24)
        picture = other / "portrait" / "00010.png"
        image = Image.open(picture).convert("RGB")
        ImageDraw.Draw(image).rectangle((200, 60, 420, 200), fill=(190, 150, 120))
        image.save(picture)
        cut = difference(sound, sound, folder, other, 24)
    print("equal takes:", same["largest_mean_difference"])
    print("hair cut out:", cut["largest_mean_difference"])
    if any(v != 0 for v in same["largest_mean_difference"].values()):
        failed.append("equal pictures differ")
    if not cut["largest_mean_difference"]["portrait"] > .5 or cut["largest_mean_difference"]["turn"] != 0:
        failed.append("the comparison misses the missing hair")
    print(f"{len(PLANTED) + 2 - len(failed)} of {len(PLANTED) + 2} as expected")
    for f in failed:
        print("FAULT", f)
    raise SystemExit(bool(failed))


if __name__ == "__main__":
    main()
