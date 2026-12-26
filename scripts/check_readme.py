"""Follow the README: run every `people` command in it from top to bottom, in one empty folder.

    python3 scripts/check_readme.py target/release/people NEW_FOLDER

Files that the README says to save are saved first. A command with a placeholder such as `...` is skipped and
listed. NEW_FOLDER/report.json keeps every command, its line, exit code and time.
"""
import argparse
import json
from pathlib import Path
import re
import shlex
import subprocess
import sys
from time import perf_counter

README = Path(__file__).resolve().parents[1] / "README.md"


def steps(text):
    """Commands and files to save, as (line, command) and (line, name, content)."""
    lines, inside, block, name = text.splitlines(), False, [], None
    for number, line in enumerate(lines, 1):
        if line.startswith("```"):
            if inside and name:
                yield number, name, "\n".join(block) + "\n"
                name = None
            inside, block = not inside, []
        elif inside:
            block.append(line)
            if line.startswith(("people ", "target/release/people ")):
                yield number, line.split(" # ")[0].strip().removeprefix("target/release/")
        else:
            for command in re.findall(r"`(people [^`]+)`", line):
                yield number, command
            if saved := re.search(r"Save this as `([\w.-]+)`", line):
                name = saved[1]


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("program", type=Path)
    parser.add_argument("folder", type=Path)
    args = parser.parse_args()
    program, out = args.program.resolve(), args.folder.resolve()
    work = out / "work"
    work.mkdir(parents=True)
    rows, seen = [], set()
    for number, what, *content in steps(README.read_text()):
        if content:
            (work / what).write_text(content[0])
            continue
        if what in seen:
            continue
        seen.add(what)
        row = dict(line=number, command=what)
        if "..." in what or "<" in what:
            row["skipped"] = "placeholder"
        else:
            start = perf_counter()
            try:
                done = subprocess.run([str(program), *shlex.split(what)[1:]], cwd=work, capture_output=True, text=True,
                                      timeout=600, stdin=subprocess.DEVNULL)
                row.update(exit=done.returncode, said=done.stderr[-300:] if done.returncode else "")
            except subprocess.TimeoutExpired:
                row.update(exit="stopped after 600 s", said="")
            row["seconds"] = round(perf_counter() - start, 1)
            print("ok  " if row["exit"] == 0 else "FAIL", f"line {number:3} {row['seconds']:6.1f} s  {what}",
                  row["said"], flush=True)
        rows.append(row)
    bad = [r for r in rows if r.get("exit", 0) != 0]
    (out / "report.json").write_text(json.dumps(dict(program=str(program), failed=len(bad), commands=rows), indent=1) + "\n")
    print(f"{len(rows)} commands, {sum('skipped' in r for r in rows)} skipped, {len(bad)} failed. {out}/report.json")
    # An empty list would mean that the README changed its form, not that all is well.
    return 1 if bad or len(rows) < 40 else 0


if __name__ == "__main__":
    sys.exit(main())
