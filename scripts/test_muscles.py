"""Damage saved muscle reports and require check_muscles.py to notice each time.

python3 scripts/test_muscles.py OUT

OUT is the folder that check_muscles.py wrote. Nothing in it is changed.
"""
from copy import deepcopy
import json
from pathlib import Path
import sys

import numpy as np

from check_muscles import check_forces, check_slopes, check_table, curves, spread


def pick(data, muscle, sample=5):
    legs = data["sweep"]["samples"][sample]["legs"]
    return next(m for m in legs["muscles"] if m["id"] == muscle and m["side"] == "left")


def longer_arm(d):
    pick(d, "SEMITENDINOSUS")["moment_arm_m"]["knee"] *= 1.02


def turned_arm(d):
    arms = pick(d, "RECTUS_FEMORIS")["moment_arm_m"]
    arms["knee"] = -arms["knee"]


def forgotten_joint(d):
    pick(d, "GASTROCNEMIUS_MEDIAL_HEAD")["moment_arm_m"]["knee"] = None


def shorter_line(d):
    pick(d, "SARTORIUS")["path_m"] -= 0.0005


def stronger(d):
    pick(d, "VASTUS_LATERALIS")["capacity"]["force_n"] *= 1.01


def stiff_tendon(d):
    pick(d, "SEMIMEMBRANOSUS")["capacity"]["tendon_strain"] *= 0.9


def pulls_while_slack(d):
    pick(d, "BICEPS_FEMORIS_LONG_HEAD")["capacity"]["reach"] = "too_short"


def silent_gap(d):
    pick(d, "POPLITEUS")["missing"] = []


def wrong_sum(d):
    d["sweep"]["samples"][5]["legs"]["greatest_moments"][2]["moment_nm"] += 0.01


def unknown_source(d):
    d["table"][0]["fibre_cm"]["source"] = "someone"


def lost_source(d):
    d["sources"] = d["sources"][1:]


DAMAGE = [
    (check_slopes, [longer_arm, turned_arm, forgotten_joint, shorter_line]),
    (check_forces, [stronger, stiff_tendon, pulls_while_slack, silent_gap, wrong_sum]),
    (check_table, [unknown_source, lost_source]),
]


def test_records():
    """A curve is not extended past its ends, and a held joint gives one curve per posture."""
    line = np.array([[0., 10., 20.], [0., 0., 0.], [1., 2., 3.]])
    records = list(curves(line))
    assert spread(records, 5.) == (1.5, 1.5, 1.5, 1)
    assert spread(records, 21.) is None
    held = np.array([[0., 0., 0.], [0., 45., 90.], [4., 5., 9.]])
    assert spread(list(curves(held)), 0.) == (4., 5., 9., 3)


def main():
    folder = Path(sys.argv[1])
    whole = json.loads((folder / "man-knee-arms.json").read_text(encoding="utf8"))
    caught = 0
    for check, damages in DAMAGE:
        check(whole)
        for damage in damages:
            broken = deepcopy(whole)
            damage(broken)
            assert broken != whole, f"{damage.__name__} changed nothing"
            try:
                check(broken)
            except AssertionError as error:
                caught += 1
                print(f"{damage.__name__}: {error}")
            else:
                raise SystemExit(f"{check.__name__} missed {damage.__name__}")
    test_records()
    print(f"{caught} of {sum(len(d) for _, d in DAMAGE)} damaged reports rejected")


if __name__ == "__main__":
    main()
