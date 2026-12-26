"""Check one commit in a clean checkout, away from the working tree.

    python3 scripts/check_commit.py                 the fast set on HEAD
    python3 scripts/check_commit.py REF --full      every test and the release acceptance run
    python3 scripts/check_commit.py --install-hook  run the fast set before every push

The checkout holds only what the commit holds, so an uncommitted file can neither hide nor cause a
failure. Each commit has its own folder. All parts
run even after one fails. Each prints one line and keeps its full log.
"""
import argparse
from collections import Counter
from concurrent.futures import ThreadPoolExecutor
import json
import os
from pathlib import Path
import re
import shutil
import signal
import subprocess
import sys
import threading
from time import gmtime, perf_counter, strftime

ROOT = Path(__file__).resolve().parents[1]
CRATES = ["fp-core", "franken-people", "fp-cli", "fp-wasm"]
# What goes into the program, as in crates/fp-cli/build.rs.
SOURCES = ["Cargo.toml", "Cargo.lock", "rust-toolchain.toml", "assets", *(f"crates/{c}" for c in CRATES)]
# These take most of the time. The fast set leaves them out.
SLOW = {"knees", "playback", "exchange", "fit", "squat"}
COMPILE = """
from pathlib import Path
files = [p for folder in ("scripts", "tools") for p in sorted(Path(folder).rglob("*.py"))]
assert files, "no Python files"
for path in files:
    compile(path.read_bytes(), str(path), "exec")
print(len(files), "files compile")
"""
HOOK = """#!/bin/sh
# Installed by scripts/check_commit.py --install-hook. Remove this file to stop the checks.
while read -r _ sha _ _; do
  case $sha in *[!0]*) python3 scripts/check_commit.py "$sha" </dev/null || exit 1 ;; esac
done
"""


def git(folder, *args):
    return subprocess.run(["git", "-C", str(folder), *args], check=True, capture_output=True,
                          text=True).stdout.strip()


def revision(folder):
    """Path dependencies compile whatever lies in the sibling folder, so say what that is."""
    try:
        edited = git(folder, "status", "--porcelain", "--untracked-files=no")
        return git(folder, "rev-parse", "--short=12", "HEAD") + (" with local edits" if edited else "")
    except (subprocess.CalledProcessError, FileNotFoundError):
        return "missing"


def installed(sha):
    """One line if the `people` on this machine was not built from the commit."""
    program = shutil.which("people")
    if not program:
        return "No `people` is installed."
    try:
        said = subprocess.run([program, "version", "--json"], capture_output=True, text=True, timeout=30)
        data = json.loads(said.stdout)["data"]
        built = data["program"]["revision"] if "program" in data else ""
    except (OSError, subprocess.TimeoutExpired, ValueError, KeyError, TypeError):
        return f"{program} is no FrankenPeople, or it cannot run."
    if not built:
        return f"The installed {program} is older than this check. It does not know its commit."
    if built == "unknown":
        return f"The installed {program} was built without Git, so its age is unknown."
    edits = " with local edits" if data["program"]["changed"] else ""
    try:
        behind = int(git(ROOT, "rev-list", "--count", f"{built}..{sha}", "--", *SOURCES))
    except subprocess.CalledProcessError:
        return f"The installed {program} is from {built[:12]}{edits}, which is not in this repository."
    if behind:
        return f"The installed {program} is {behind} commits behind, at {built[:12]}{edits}."
    return f"The installed {program} is from {built[:12]}{edits}." if edits else ""


def link_siblings(work):
    """The main checkout has the siblings, also when this script runs from a linked worktree."""
    main = Path(git(ROOT, "rev-parse", "--path-format=absolute", "--git-common-dir")).parent
    for beside in (ROOT.parent, main.parent):
        for name in ("franken_threed", "frankensim", "sculta"):
            folder, link = beside / name, work / name
            if folder.is_dir() and not os.path.lexists(link):
                link.symlink_to(folder.resolve())


def checkout(work, sha):
    """Reuse a clean copy of this commit. Never overwrite an existing checkout."""
    work = work / "trees" / sha
    here = work / "franken_people"
    if not here.exists():
        subprocess.run(["git", "clone", "-q", "--shared", "--no-checkout", str(ROOT), str(here)],
                       check=True)
        git(here, "checkout", "-q", "--detach", sha)
    left = git(here, "status", "--porcelain")
    if git(here, "rev-parse", "HEAD") != sha or left:
        raise SystemExit(f"The checkout in {here} is not clean:\n{left}")
    link_siblings(work)
    return here


def reasons(log, most=6):
    """The lines of a failed log that say what broke and where."""
    broken = re.findall(r"^test (.+) \.\.\. FAILED$", log, re.M)
    if broken:
        more = [f"and {len(broken) - most} more"] if len(broken) > most else []
        said = Counter(re.findall(r"^thread .+ panicked at .+:\n(.+)", log, re.M))
        why = [f"{n} times: {text}" if n > 1 else text for text, n in said.most_common(2)]
        return broken[:most] + more + why
    # Formatting names the place in one line, and compilers in the line after the message.
    places = re.findall(r"^Diff in .+|^error(?:\[\w+\])?: .+\n *--> .+", log, re.M)
    if places:
        return [re.sub(r"\n *--> ", " at ", p) for p in places[:most]]
    # Cargo also writes its build messages here, one JSON object to a line.
    return [line for line in log.strip().splitlines() if not line.startswith("{")][-most:]


def kill(child):
    """Cargo starts compilers of its own, so stop the whole group."""
    try:
        os.killpg(child.pid, signal.SIGKILL)
    except ProcessLookupError:
        pass
    child.wait()


class Run:
    def __init__(self, here, logs, limit):
        self.here, self.logs, self.limit = here, logs, limit
        # Never build into a folder that another checkout uses. Cargo knows our crates by their
        # place in the workspace and goes by file times, so it would take the other one's crate.
        self.env = dict(os.environ, CARGO_TERM_COLOR="never", PYTHONDONTWRITEBYTECODE="1",
                        CARGO_TARGET_DIR=str(here / "target"))
        # A hook runs with Git's own variables, which would point at the wrong repository.
        for name in [k for k in self.env if k.startswith("GIT_")]:
            del self.env[name]
        self.parts, self.live, self.lock = [], set(), threading.Lock()

    def part(self, name, command, folder=None):
        """Run one command. A missing tool or a run past its limit is a failure."""
        log = self.logs / f"{name}.log"
        start = perf_counter()
        with log.open("w") as out:
            try:
                child = subprocess.Popen([str(c) for c in command], cwd=folder or self.here,
                                         env=self.env, stdin=subprocess.DEVNULL, stdout=out,
                                         stderr=subprocess.STDOUT, start_new_session=True)
                self.live.add(child)
                try:
                    code = child.wait(timeout=self.limit)
                except subprocess.TimeoutExpired:
                    kill(child)
                    code = f"stopped after {self.limit} s"
                self.live.discard(child)
            except OSError as why:
                code = f"cannot start: {why}"
        text = log.read_text(errors="replace")
        counts = re.findall(r"^test result: \w+\. (\d+) passed; (\d+) failed", text, re.M)
        if code == 0 and command[0] == "rch":
            if not any(line.startswith("{") and remote_success(line) for line in text.splitlines()):
                code = "missing completed remote execution"
        if code == 0 and name in ("tests", "acceptance") and not any(int(p) for p, _ in counts):
            code = "no passing test reported"
        done = dict(name=name, command=[str(c) for c in command], exit=code,
                    seconds=round(perf_counter() - start, 1), log=str(log),
                    passed=sum(int(p) for p, _ in counts), failed=sum(int(f) for _, f in counts))
        with self.lock:
            self.parts.append(done)
            tests = f"{done['passed']} passed" if counts else ""
            if done["failed"]:
                tests = f"{done['failed']} failed, {tests}"
            print(f"{'ok  ' if code == 0 else 'FAIL'} {name:<26}{done['seconds']:>8.1f} s  {tests}",
                  flush=True)
            if code != 0:
                for line in reasons(text):
                    print(f"       {line[:200]}")
                print(f"       {f'exit {code}' if isinstance(code, int) else code}, see {log}",
                      flush=True)
        return done


def remote_success(line):
    try:
        result = json.loads(line)
    except ValueError:
        return False
    return (result.get("location"), result.get("outcome"), result.get("remote_exit_code")) == (
        "remote", "completed", 0)


def tests(log):
    """Name, folder and program of every test that cargo built."""
    for line in Path(log).read_text(errors="replace").splitlines():
        if not line.startswith("{"):
            continue
        made = json.loads(line)
        if (made.get("reason") == "compiler-artifact" and made.get("executable")
                and made["profile"]["test"]):
            yield made["target"]["name"], Path(made["manifest_path"]).parent, made["executable"]


def check(run, full):
    pool = ThreadPoolExecutor(max_workers=8)
    try:
        parts(run, full, pool)
    except BaseException:
        # The parts run in groups of their own, so Ctrl-C does not reach them by itself.
        pool.shutdown(wait=False, cancel_futures=True)
        for child in list(run.live):
            kill(child)
        raise
    finally:
        pool.shutdown()


def parts(run, full, pool):
    managed = shutil.which("rch") is not None or run.env.get("RCH_REQUIRE_REMOTE") == "1"

    def cargo(*args):
        prefix = ["rch", "--json", "exec", "--require-remote", "--"] if managed and args[0] != "fmt" else []
        return [*prefix, "cargo", *args]

    every = [x for crate in CRATES for x in ("-p", crate)]
    jobs = [pool.submit(run.part, "format", cargo("fmt", "--check", *every))]
    # The scripts need exported models to do more. The acceptance run gives them some.
    jobs.append(pool.submit(run.part, "python", [sys.executable, "-c", COMPILE]))
    if full:
        jobs.append(pool.submit(run.part, "rebuild", [
            sys.executable, "scripts/rebuild.py", run.logs / "replay",
            "--sculta-source", run.here.parent / "sculta",
            "--compiler-cache", run.logs.parent.parent / "sculta-builds"]))
    # Cargo lets one build at a time into a target folder, so these follow each other.
    if managed:
        # Executables built for a worker may not run on the host.
        targets = []
        if not full:
            targets = ["--lib", "--bins"]
            for crate in CRATES:
                for test in sorted((run.here / "crates" / crate / "tests").glob("*.rs")):
                    if test.stem not in SLOW | {"acceptance"}:
                        targets.extend(["--test", test.stem])
        run.part("tests", cargo("test", "--locked", *every, *targets))
    else:
        built = run.part("build", cargo("test", "--locked", "--no-run", "--message-format=json",
                                        *every))
    if not managed and built["exit"] == 0:
        found = list(tests(built["log"]))
        if not found:
            raise SystemExit("Cargo built no tests")
        for name, folder, program in found:
            if name == "acceptance" or (name in SLOW and not full):
                continue
            jobs.append(pool.submit(run.part, f"rust-{name}", [program], folder))
    run.part("clippy", cargo("clippy", "--locked", "--all-targets", *every, "--", "-D",
                             "warnings"))
    if full:
        run.part("wasm", cargo("check", "--locked", "-p", "fp-wasm", "--target",
                               "wasm32-unknown-unknown"))
        run.part("acceptance", cargo("test", "--locked", "--release", "-p", "fp-cli", "--test",
                                     "acceptance", "--", "--ignored"))
    for job in jobs:
        job.result()


def acceptance(logs, sha):
    """What the logs know about the acceptance run, for a run that left it out."""
    for file in sorted(logs.glob("*/summary.json"), key=lambda f: f.stat().st_mtime, reverse=True):
        old = json.loads(file.read_text())
        ran = next((p for p in old["parts"] if p["name"] == "acceptance"), None)
        if ran:
            ended = "passed" if ran["exit"] == 0 else "FAILED"
            where = "this commit" if old["commit"] == sha else f"{old['commit'][:12]}, not this one"
            return f"It last {ended} on {where}. See {file}"
    return f"No run of it is on record in {logs}"


def install():
    hook = Path(git(ROOT, "rev-parse", "--path-format=absolute", "--git-path", "hooks/pre-push"))
    if hook.exists():
        raise SystemExit(f"{hook} exists. Add this to it by hand:\n\n{HOOK}")
    hook.parent.mkdir(parents=True, exist_ok=True)
    hook.write_text(HOOK)
    hook.chmod(0o755)
    print(f"Wrote {hook}. Every push now runs the fast set first.")
    return 0


def main():
    parser = argparse.ArgumentParser(description=__doc__,
                                     formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("ref", nargs="?", default="HEAD")
    parser.add_argument("--full", action="store_true",
                        help="add the slow tests, Wasm, Sculta replay and the release acceptance run")
    parser.add_argument("--work", type=Path, default=ROOT / "target/check-commit",
                        help="folder for the checkout and the logs")
    parser.add_argument("--limit", type=int, default=1800, help="seconds for each part")
    parser.add_argument("--install-hook", action="store_true")
    args = parser.parse_args()
    if args.install_hook:
        return install()
    sha = git(ROOT, "rev-parse", "--verify", f"{args.ref}^{{commit}}")
    work = args.work.resolve()
    start = perf_counter()
    logs = work / "logs" / f"{sha[:12]}-{strftime('%Y%m%dT%H%M%SZ', gmtime())}"
    logs.mkdir(parents=True)
    here = checkout(work, sha)
    beside = {name: revision(here.parent / name) for name in ("franken_threed", "frankensim", "sculta")}
    print(f"{sha[:12]} {git(here, 'log', '-1', '--format=%s')}")
    print("with " + ", ".join(f"{k} {v}" for k, v in beside.items()), flush=True)
    run = Run(here, logs, args.limit)
    check(run, args.full)
    bad = [p["name"] for p in run.parts if p["exit"] != 0]
    summary = dict(commit=sha, siblings=beside, full=args.full,
                   seconds=round(perf_counter() - start, 1), failed=bad, parts=run.parts)
    (logs / "summary.json").write_text(json.dumps(summary, indent=1) + "\n")
    count = sum(p["passed"] for p in run.parts)
    print(f"{'FAILED: ' + ', '.join(bad) if bad else 'All parts passed'}. {count} Rust tests, "
          f"{len(run.parts)} parts, {summary['seconds']:.0f} s. {logs}/summary.json")
    if not args.full:
        print(f"LEFT OUT: the acceptance run, Sculta replay, Wasm and the slow tests. Add --full to run them.\n"
              f"Acceptance: {acceptance(logs.parent, sha)}")
    note = installed(sha)
    if note:
        print(note)
    return 1 if bad else 0


if __name__ == "__main__":
    sys.exit(main())
