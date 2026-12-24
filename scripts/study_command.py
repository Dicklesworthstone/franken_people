"""Preserve commands, both output streams and failures for the visual studies."""
from hashlib import file_digest
import json
from pathlib import Path
import subprocess

ROOT = Path(__file__).resolve().parents[1]


def digest(path):
    with path.open("rb") as data:
        return file_digest(data, "sha256").hexdigest()


def run(output, *args, record=None, timeout_s=21600):
    """Write a receipt even on a failed launch or a stalled external renderer."""
    argv = list(map(str, args))
    errors = output.with_suffix(output.suffix + ".err")
    receipt = record or output.with_suffix(output.suffix + ".command.json")
    result = dict(argv=argv, cwd=str(ROOT), timeout_s=timeout_s, exit_status=None)
    with output.open("xb") as out, errors.open("xb") as err:
        try:
            proc = subprocess.run(argv, cwd=ROOT, stdout=out, stderr=err, timeout=timeout_s)
            result["exit_status"] = proc.returncode
        except (OSError, subprocess.TimeoutExpired) as exc:
            result["failure"] = str(exc)
    result.update(stdout_sha256=digest(output), stderr_sha256=digest(errors))
    with receipt.open("x", encoding="utf8") as log:
        json.dump(result, log, allow_nan=False, indent=2)
    if result["exit_status"] != 0:
        reason = result.get("failure", f"exit {result['exit_status']}")
        raise ValueError(f"{reason}, see {output} and {errors.name}")
    return output


def command(folder, label, *args):
    return run(folder/(label+".log"), *args, record=folder/(label+".json"))
