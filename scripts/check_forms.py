"""Fit each example and log the native posed meshes and joint reports separately."""
import argparse
from hashlib import sha256
import json
from pathlib import Path
import subprocess
from time import perf_counter

PROFILES = {
    "adult": ["--example", "adult"],
    "woman": ["--example", "woman"],
    "muscular": ["--example", "muscular"],
    "child": ["--example", "child"],
    "boy": ["--example", "boy"],
    "short": ["--sex", "male", "--age", "36", "--height", "160cm", "--weight", "100kg",
              "--body-fat", "38"],
    "tall": ["--sex", "female", "--age", "28", "--height", "187.96cm", "--weight", "55kg",
             "--body-fat", "18"],
}


def check(binary, root, poses):
    binary = binary.resolve(strict=True)
    root.mkdir(parents=True, exist_ok=False)
    print("people", sha256(binary.read_bytes()).hexdigest(), flush=True)
    failures = []

    def run(file, verb, *args):
        argv = [verb, *subject, *args, "--json"]
        if file:
            argv.extend(["-o", file])
        start = perf_counter()
        proc = subprocess.run([binary, *argv], cwd=root, stdin=subprocess.DEVNULL,
                              capture_output=True, text=True, timeout=90)
        event = dict(argv=argv, exit=proc.returncode, stdout=proc.stdout, stderr=proc.stderr,
                     time_s=perf_counter()-start)
        with (root/"events.jsonl").open("a") as f:
            f.write(json.dumps(event) + "\n")
        if proc.returncode:
            failures.append((file, proc.stderr[:320]))
            return None
        response = json.loads(proc.stdout)
        if not response["ok"] or proc.stderr:
            raise ValueError("Unexpected result")
        data = response["data"]
        if file and sha256((root/file).read_bytes()).hexdigest()!=data["artifact"]["sha256"]:
            raise ValueError("Artifact digest mismatch")
        return data

    for name, subject in PROFILES.items():
        profile = run(name+".glb", "create")
        if not profile:
            continue
        fit = profile["fit"]
        if name == "muscular" and (fit["muscle_control"] != 1 or fit["muscle_source"] != "explicit"):
            raise ValueError("Muscular example lost its explicit control")
        if abs(fit["height_error_m"]) > 1e-10 or abs(fit["mass_error_kg"]) > 1e-6:
            raise ValueError("Fit constraint changed")
        print(name, fit["height_m"], fit["mass_proxy_kg"], fit["transverse_correction"], flush=True)
        with (root/(name+".json")).open("x") as f:
            json.dump(profile, f)
        run(None, "measure")
    for name, subject in PROFILES.items():
        for pose in poses:
            run(name+"-"+pose+".obj", "pose", "--preset", pose)
            run(None, "joints", "--preset", pose)
    if failures:
        raise RuntimeError(failures)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("binary", type=Path)
    parser.add_argument("directory", type=Path)
    parser.add_argument("--poses", nargs="*", default=["a-pose", "stand", "seated", "reach", "squat"])
    options = parser.parse_args()
    check(options.binary, options.directory, options.poses)
