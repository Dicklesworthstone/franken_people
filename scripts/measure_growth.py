"""Read the public aggregate tables in Snyder et al., UM-HSRI-77-17 (1977).

python3 scripts/measure_growth.py --fetch out/measurements
python3 scripts/measure_growth.py out/measurements

Only the independent comparison reads these statistics. Each file is a
sex-specific table of group summaries. There are no individual records.
"""
import argparse
import csv
from hashlib import sha256
import json
from pathlib import Path
from urllib.request import Request, urlopen


AGES = (3, 5, 8, 11, 14, 17)
BASE = "https://math.nist.gov/~SRessler/anthrokids/data1977/"
TABLE = {"stature": 67, "head": 175, "shoulders": 215,
         "arm_circumference": 231, "arm_depth": 235, "suprasternale": 319,
         "trochanter": 379}
HASH = {
    "67f": "ee58b0c9f224c7ba82c789c59a53155eb1249d256509e35a7374362dde575f5c",
    "67m": "8f287b9a79c40c530ea5d5d8d36a1c46adea8635cac5260ace5f287cbbaa40cc",
    "175f": "635639a64702578a391caaa8d518e3542661302fd6f83de0b8213258b9f8d559",
    "175m": "3e60f93452115aeb92ff81099ba33a2f75bbcf428f69d3fed8c6da93ac1a7260",
    "215f": "5564f07021fc6715e4e5834e5cfe98d4dc68b4be2ea347042f1ac5b2c7736709",
    "215m": "bb8c4e8d7c941dd38923513f9543b52d5dfddb9c08daa8b4c86f8c16bd227e83",
    "231f": "287fe9f7dd83d4c6155796d5a4fdcd3333d1ad4663a7e87b11f734f97488218a",
    "231m": "e767ea363c36406aeb520e78c4f8bebfe6b4bf8cb4e1c0651f30ad6c7370eb72",
    "235f": "b05f9a6d08192f3c2a43b7350b09d4e20296c1565a70435693d87bba94108cb3",
    "235m": "b3ea21a8f0dc90be397233ed8eb3c735bb44895a665bce559c84d40addfb5497",
    "319f": "582a4593582caf7a15171c77d2c8564b1d84cc15486ffa310b1df371439b4c15",
    "319m": "3b6631b61dcd117db384a0a8ad118ce5bb88bf49850b6d10ff8e3718eae8017f",
    "379f": "9721200b29b1239b06a6c309a571398253b931cf7ab45859a31c64c39aae2895",
    "379m": "6081d4bed15479e87f0456b5a06533794411f537600830b11af65c4a76eed29a",
}


def check_bytes(name, raw):
    if sha256(raw).hexdigest() != HASH[name]:
        raise ValueError(f"unrecognized aggregate table {name}")


def fetch(directory):
    directory.mkdir(parents=True, exist_ok=False)
    for name in HASH:
        path = name + ".csv"
        request = Request(BASE + path, headers={
            "User-Agent": "FrankenPeople/1.0 (public aggregate comparison)",
        })
        with urlopen(request, timeout=30) as response:
            raw = response.read(32768)
        check_bytes(name, raw)
        with (directory / path).open("xb") as out:
            out.write(raw)


def ratios(values, *, allow_missing_arm=False):
    stature = values["stature"]

    def arm(key):
        value = values[key]
        if value is None:
            if allow_missing_arm:
                return None
            raise ValueError(f"missing {key}")
        return value / stature

    return dict(head=values["head"] / stature,
                shoulders=values["shoulders"] / stature,
                trunk=(values["suprasternale"]-values["trochanter"]) / stature,
                leg=values["trochanter"] / stature,
                arm_circumference=arm("arm_circumference"),
                arm_depth=arm("arm_depth"))


def read(directory):
    # These are ratios of means. The counts for different landmarks differ.
    groups = {}
    for sex in ("female", "male"):
        for key, page in TABLE.items():
            name = str(page) + sex[0]
            raw = (directory / (name + ".csv")).read_bytes()
            check_bytes(name, raw)
            table = list(csv.reader(raw.decode("ascii").splitlines()))
            if table[2][:3] != ["AGE/YRS", "N", "MEAN"]:
                raise ValueError("unexpected table columns")
            for age in AGES:
                band = "2.0-3.5" if age == 3 else f"{age-.5}-{age+.5}"
                row, = [row for row in table if row and row[0].strip() == band]
                group = groups.setdefault((age, sex), dict(age_band=band, n={}, mean_m={}))
                group["n"][key] = int(row[1])
                group["mean_m"][key] = float(row[2]) / 100.
    for group in groups.values():
        group["ratio"] = ratios(group["mean_m"])
    return groups


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("directory", type=Path)
    parser.add_argument("--fetch", action="store_true")
    args = parser.parse_args()
    if args.fetch:
        fetch(args.directory)
    for (year, population), stats in read(args.directory).items():
        print(json.dumps(dict(year=year, sex=population, **stats), allow_nan=False))
