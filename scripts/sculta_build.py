"""Build the native authoring executable from a Git object, without checking it out."""
from hashlib import sha256
from hmac import compare_digest
from io import BytesIO
import json
import os
from pathlib import Path
import shutil
import subprocess
import tarfile
import tempfile
import tomllib
from time import perf_counter

PIN = "bdf85539a2b458ba50e2acd92ec8a15d3bbc048b"
INPUTS = ("Cargo.toml", "Cargo.lock", "LICENSE", "crates", "grammar", "lib")


def digest(path):
    with path.open("rb") as stream:
        hasher = sha256()
        for block in iter(lambda: stream.read(1024 * 1024), b""):
            hasher.update(block)
    return hasher.hexdigest()


def check(exe, revision=PIN, allow_unpinned=False):
    """A development version string alone cannot identify the compiler."""
    exe = Path(exe).resolve(strict=True)
    note = exe.with_name("sculta-build.json")
    record = json.loads(note.read_bytes()) if note.exists() else {}
    if not isinstance(record, dict):
        raise ValueError(f"Invalid Sculta build receipt {note}")
    found = record.get("revision")
    if not allow_unpinned and (found != PIN or revision != PIN):
        raise ValueError(f"Sculta revision {found or 'unknown'}, expected {PIN}. "
                         "Build the pin or pass --allow-unpinned for a comparison.")
    if found and revision != PIN and found != revision:
        raise ValueError(f"Sculta revision {found}, expected {revision}")
    binary = digest(exe)
    if note.exists() and (not compare_digest(str(record.get("executable_sha256")).encode(),
                                            binary.encode()) or record.get("exit") != 0):
        raise ValueError(f"Sculta build receipt disagrees with {exe}")
    return dict(record, executable=str(exe), executable_sha256=binary, pinned=found == PIN)


def locked_registry(src, env):
    """Send whole crate archives. Source sync excludes directories called build,
    even when a dependency such as thiserror keeps Rust sources in one.
    """
    fetch = subprocess.run(["cargo", "fetch", "--locked"], cwd=src, env=env,
                           capture_output=True, timeout=900)
    log = src.parent / "fetch.log"
    log.write_bytes(fetch.stderr)
    if fetch.returncode:
        raise RuntimeError(f"Sculta dependency fetch failed, see {log}")
    registry = Path(env.get("CARGO_HOME", Path.home() / ".cargo")) / "registry"
    dest = src / "locked-registry"
    dest.mkdir()
    for package in tomllib.loads((src / "Cargo.lock").read_text())["package"]:
        if "source" not in package:
            continue
        if package["source"] != "registry+https://github.com/rust-lang/crates.io-index":
            raise ValueError(f"Unexpected dependency source for {package['name']}")
        name, version = package["name"], package["version"]
        lower = name.lower()
        prefix = (str(len(name)) if len(name) < 3 else "3/" + lower[0] if len(name) == 3
                  else lower[:2] + "/" + lower[2:4])
        key = Path(prefix) / lower
        filename = f"{name}-{version}.crate"
        for index in sorted((registry / "index").glob("index.crates.io-*")):
            cache = index / ".cache" / key
            archive = registry / "cache" / index.name / filename
            if not (cache.is_file() and archive.is_file()):
                continue
            # A sparse cache alternates version strings and JSON rows after its header.
            rows = cache.read_bytes().split(b"\0")
            if version.encode() not in rows:
                continue
            row = rows[rows.index(version.encode()) + 1]
            info = json.loads(row)
            if ((info["name"], info["vers"], info["cksum"]) != (name, version, package["checksum"])
                    or not compare_digest(digest(archive), package["checksum"])):
                raise ValueError(f"Cargo.lock mismatch for {filename}")
            shutil.copyfile(archive, dest / filename)
            target = dest / "index" / key
            target.parent.mkdir(parents=True, exist_ok=True)
            with target.open("ab") as stream:
                stream.write(row + b"\n")
            break
        else:
            raise ValueError(f"Missing crates.io sparse cache entry for {filename} in {registry}")
    (src / ".cargo").mkdir()
    (src / ".cargo/config.toml").write_text(
        '[source.crates-io]\nreplace-with = "locked-local"\n'
        '[source.locked-local]\nlocal-registry = "locked-registry"\n')


def build(source, cache, revision=PIN, allow_unpinned=False):
    def git(*args):
        return subprocess.check_output(["git", "-C", str(source), *args], timeout=120)

    revision = git("rev-parse", "--verify", "--end-of-options",
                   revision + "^{commit}").decode().strip()
    if revision != PIN and not allow_unpinned:
        raise ValueError(f"Sculta revision {revision}, expected {PIN}")
    tree = git("rev-parse", revision + "^{tree}").decode().strip()
    rust = subprocess.check_output(["rustc", "-vV"], text=True, timeout=60)
    host = next(line.split()[1] for line in rust.splitlines() if line.startswith("host:"))
    folder = Path(cache).resolve() / revision / host
    folder.mkdir(parents=True, exist_ok=True)
    binary = "sculta.exe" if os.name == "nt" else "sculta"
    for note in sorted(folder.glob("*/sculta-build.json")):
        record = check(note.with_name(binary), revision, allow_unpinned)
        if record["revision"] != revision or record["tree"] != tree or record["host"] != host:
            raise ValueError(f"Wrong Sculta checkout in {note}")
        return dict(record, reused=True)

    # Each attempt has an empty source and target, even after a failed or
    # simultaneous build. The receipt appears only beside a completed binary.
    attempt = Path(tempfile.mkdtemp(dir=folder, prefix="build-"))
    src = attempt / "source"
    src.mkdir()
    archive = git("archive", "--format=tar", revision, "--", *INPUTS)
    with tarfile.open(fileobj=BytesIO(archive), mode="r:") as tar:
        for member in tar:
            dest = src / member.name
            if member.isdir():
                continue
            if not member.isfile() or src not in dest.resolve().parents:
                raise ValueError(f"Unexpected Sculta archive member {member.name!r}")
            dest.parent.mkdir(parents=True, exist_ok=True)
            with dest.open("xb") as stream:
                shutil.copyfileobj(tar.extractfile(member), stream)
    command = ["cargo", "build", "--release", "--locked", "-p", "sculta-cli", "--target", host]
    managed = shutil.which("rch") is not None or os.getenv("RCH_REQUIRE_REMOTE") == "1"
    env = dict(os.environ, CARGO_TARGET_DIR=str(src / "target"))
    start = perf_counter()
    if managed:
        # The worker need not have our registry state. Cargo verifies the
        # locked archives when fetching them. Only ship this isolated build.
        subprocess.run(["git", "init", "-q"], cwd=src, check=True, timeout=60)
        locked_registry(src, env)
        command = ["rch", "--json", "exec", "--require-remote", "--", *command, "--offline", "-j", "1"]
    run = subprocess.run(command, cwd=src, env=env, capture_output=True, timeout=3600)
    (attempt / "stdout.log").write_bytes(run.stdout)
    (attempt / "stderr.log").write_bytes(run.stderr)
    record = dict(revision=revision, tree=tree, host=host, host_rustc=rust,
                  archive_sha256=sha256(archive).hexdigest(), lock_sha256=digest(src / "Cargo.lock"),
                  command=command, seconds=perf_counter()-start, exit=run.returncode)
    (attempt / "attempt.json").write_text(json.dumps(record, indent=2))
    if run.returncode:
        raise RuntimeError(f"Sculta build exited {run.returncode}, see {attempt}\n"
                           + run.stderr.decode(errors="replace")[-1200:])
    if managed:
        result = json.loads(run.stdout)
        if (result.get("location"), result.get("outcome"), result.get("remote_exit_code")) != (
                "remote", "completed", 0):
            raise RuntimeError(f"Unverified remote Sculta build, see {attempt}")
        record["worker"] = result["worker_id"]
    exe = attempt / binary
    shutil.copy2(src / "target" / host / "release" / binary, exe)
    record["executable_sha256"] = digest(exe)
    with (attempt / "sculta-build.json").open("x") as out:
        json.dump(record, out, indent=2)
    return dict(check(exe, revision, allow_unpinned), reused=False)
