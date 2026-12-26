"""Build the program from a clean checkout, an edited one and an unpacked archive, and see that each
says truly what it was built from, in `people version` and in the files that it exports.

    python3 scripts/check_revision.py out/revision
    python3 scripts/check_revision.py out/revision --target-dir FOLDER   use built dependencies

It tests the committed state. Cargo lets one build at a time into a target folder, so the builds
follow each other. The exports of one program run side by side. The GLB reader is the one below and
shares no code with the program. Everything measured goes to report.json.

The programs also name the commits of two projects beside this one. When somebody commits there while
this runs, the builds cannot be compared. It then names the project and ends with 2. Run it again.
"""
import argparse
from concurrent.futures import ThreadPoolExecutor
from hashlib import sha256
import json
import os
from pathlib import Path
import shutil
import struct
import subprocess
import sys
from time import perf_counter

from check_commit import ROOT, checkout, git, link_siblings

EXPORTS = {
    "surface.glb": ["pose", "--example", "adult", "--preset", "stand"],
    "portrait.glb": ["portrait", "--example", "adult", "--hair", "none"],
    "bones.glb": ["anatomy", "--example", "adult", "--layer", "bone"],
    "surface.obj": ["pose", "--example", "adult", "--preset", "stand"],
    "bones.obj": ["anatomy", "--example", "adult", "--layer", "bone"],
}


# As in crates/fp-cli/build.rs.
BESIDE = {"franken_threed": ["crates/f3d-core", "crates/f3d-math"], "frankensim": ["crates/fs-biomech"]}


class Checks:
    def __init__(self):
        self.rows = []

    def same(self, name, found, wanted):
        ok = found == wanted
        self.rows.append(dict(check=name, found=found, wanted=wanted, ok=ok))
        print(f"{'ok  ' if ok else 'FAIL'} {name}{'' if ok else f': {found!r}, not {wanted!r}'}", flush=True)


def glb_program(data):
    """The stamp in a GLB, read from the bytes."""
    magic, version, length = struct.unpack_from("<4sII", data)
    size, kind = struct.unpack_from("<I4s", data, 12)
    assert (magic, version, length, kind) == (b"glTF", 2, len(data), b"JSON"), "not a GLB"
    return json.loads(data[20:20 + size])["asset"]["extras"].get("program")


def obj_program(data):
    lines = [x for x in data.decode().splitlines()[:8] if x.startswith("# built from ")]
    return lines[0].removeprefix("# built from ") if len(lines) == 1 else lines


def neighbours(beside):
    """What the crates that come from the folders beside a checkout were built from. `beside` holds the
    checkout and the links to its neighbours."""
    return {name: dict(revision=git((beside / name).resolve(), "rev-parse", "HEAD"),
                       changed=bool(git((beside / name).resolve(), "--no-optional-locks", "status", "--porcelain", "--", *paths)))
            for name, paths in BESIDE.items()}


class Builder:
    def __init__(self, out, target, beside):
        self.out, self.target, self.builds, self.beside = out, target, [], beside
        self.near = neighbours(beside)
        self.env = dict(os.environ, CARGO_TARGET_DIR=str(target), CARGO_INCREMENTAL="0", CARGO_TERM_COLOR="never")
        for name in [k for k in self.env if k.startswith("GIT_")]:
            del self.env[name]

    def cargo(self, name, here, *args):
        # Other checkouts may use this target folder, and cargo tells them apart by file times.
        for path in [*(here / "crates").rglob("*"), *(here / "assets").rglob("*")]:
            if path.is_file():
                path.touch()
        log, start = self.out / f"{name}.log", perf_counter()
        with log.open("w") as text:
            code = subprocess.run(["cargo", *args], cwd=here, env=self.env, stdin=subprocess.DEVNULL,
                                  stdout=text, stderr=subprocess.STDOUT).returncode
        self.builds.append(dict(name=name, command=["cargo", *args], exit=code, seconds=round(perf_counter() - start, 1)))
        now = neighbours(self.beside)
        for project in now:
            if now[project] != self.near[project]:
                print(f"{project} moved from {self.near[project]} to {now[project]} while {name} was built. Run this again.")
                raise SystemExit(2)
        if code:
            raise SystemExit(f"FAIL {name} does not build, see {log}")

    def build(self, name, here):
        self.cargo(name, here, "build", "--locked", "-p", "fp-cli", "--bin", "people")
        program = self.out / name / "people"
        program.parent.mkdir()
        shutil.copy2(self.target / "debug/people", program)
        return program


def said(program, env):
    """What a program says about itself, and the stamps and digests of its exports."""
    def run(*args):
        return subprocess.run([str(program), *args], env=env, capture_output=True, text=True, check=True).stdout

    def export(item):
        name, args = item
        path = program.parent / name
        run(*args, "-o", str(path))
        data = path.read_bytes()
        return name, (glb_program if name.endswith("glb") else obj_program)(data), sha256(data).hexdigest()

    with ThreadPoolExecutor(3) as pool:
        files = list(pool.map(export, EXPORTS.items()))
    data = json.loads(run("version", "--json"))["data"]
    return dict(version=data["program"], assets=data["assets"], short=run("--version").strip(),
                stamps={n: s for n, s, _ in files}, files={n: d for n, _, d in files},
                program_sha256=sha256(program.read_bytes()).hexdigest())


def main():
    ask = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ask.add_argument("out", type=Path, help="a new folder")
    ask.add_argument("--target-dir", type=Path, help="build folder with dependencies that are already built")
    args = ask.parse_args()
    out = args.out.resolve()
    out.mkdir(parents=True)
    sha = git(ROOT, "rev-parse", "HEAD")
    here = checkout(out / "clone", sha)
    builder, checks, results = Builder(out, (args.target_dir or out / "target").resolve(), here.parent), Checks(), {}
    assets = {name: sha256((here / f"assets/{file}.fpsolid").read_bytes()).hexdigest()
              for name, file in (("body", "body"), ("portrait", "portrait"), ("anatomy", "anatomy"))}

    def look(name, program, revision, changed, mark):
        r = results[name] = said(program, builder.env)
        v = r["version"]
        checks.same(f"{name}: commit", v["revision"], revision)
        checks.same(f"{name}: changed", v["changed"], changed)
        checks.same(f"{name}: siblings", v["beside"], builder.near)
        checks.same(f"{name}: digests of the assets", r["assets"], assets)
        checks.same(f"{name}: --version", r["short"], f"people {v['version']} {mark}")
        for file, stamp in r["stamps"].items():
            checks.same(f"{name}: {file}", stamp, v if file.endswith("glb") else mark)

    clean = builder.build("clean", here)
    look("clean", clean, sha, False, sha[:12])
    again = builder.build("again", here)
    checks.same("two builds of one commit are the same program", sha256(again.read_bytes()).hexdigest(),
                results["clean"]["program_sha256"])

    # A note beside the sources does not go into the program, and an edit of the sources does.
    (here / "docs/a-note.md").write_text("Not part of the program.\n")
    noted = builder.build("noted", here)
    checks.same("a file outside the sources changes nothing", sha256(noted.read_bytes()).hexdigest(),
                results["clean"]["program_sha256"])
    lib = here / "crates/fp-core/src/lib.rs"
    lib.write_text(lib.read_text() + "// An edit that nobody committed.\n")
    look("edited", builder.build("edited", here), sha, True, sha[:12] + "+")

    # The archive lies inside the repository of this script, or of whoever holds the output folder.
    bare = out / "unpacked/franken_people"
    bare.mkdir(parents=True)
    subprocess.run(["git", "init", "-q", str(out / "unpacked")], check=True, env=builder.env)
    packed = subprocess.run(["git", "-C", str(here), "archive", sha], check=True, capture_output=True).stdout
    subprocess.run(["tar", "-x", "-C", str(bare)], input=packed, check=True)
    link_siblings(out / "unpacked")
    (bare / ".rch").mkdir()
    (bare / ".rch/config.toml").write_text("[general]\nforce_local = true\n")
    look("archive", builder.build("archive", bare), "unknown", None, "unknown")

    # The browser module carries the same text. The test in the crate reads it through its interface.
    lib.write_text(lib.read_text().removesuffix("// An edit that nobody committed.\n"))
    builder.cargo("wasm", here, "build", "--locked", "-p", "fp-wasm", "--target", "wasm32-unknown-unknown")
    module = (builder.target / "wasm32-unknown-unknown/debug/fp_wasm.wasm").read_bytes()
    start = module.find(b'{"version":"')
    text = json.JSONDecoder().raw_decode(module[start:start + 2000].decode("latin-1"))[0] if start >= 0 else None
    checks.same("wasm", text, results["clean"]["version"] | {"target": "wasm32-unknown-unknown"})

    bad = [r["check"] for r in checks.rows if not r["ok"]]
    report = dict(commit=sha, siblings=builder.near, assets=assets, checks=checks.rows, builds=builder.builds, results=results,
                  failed=bad, exit=int(bool(bad)))
    (out / "report.json").write_text(json.dumps(report, indent=1) + "\n")
    print(f"{len(checks.rows) - len(bad)} of {len(checks.rows)} checks passed. {out}/report.json")
    return int(bool(bad))


if __name__ == "__main__":
    sys.exit(main())
