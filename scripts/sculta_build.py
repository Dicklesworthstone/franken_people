"""Build the native authoring executable from a Git object, without checking it out."""
from contextlib import contextmanager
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


def read_object(data, source):
    try:
        value = json.loads(data)
    except ValueError as error:
        raise ValueError(f"Invalid JSON in {source}") from error
    if not isinstance(value, dict):
        raise ValueError(f"Expected a JSON object in {source}")
    return value


def check(exe, revision=PIN, allow_unpinned=False):
    """A development version string alone cannot identify the compiler."""
    exe = Path(exe).resolve(strict=True)
    note = exe.with_name("sculta-build.json")
    record = read_object(note.read_bytes(), note) if note.exists() else {}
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


def registry_inputs(src, env):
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
    dest = Path("locked-registry")
    files = {Path(".cargo/config.toml"): (
        b'[source.crates-io]\nreplace-with = "locked-local"\n'
        b'[source.locked-local]\nlocal-registry = "locked-registry"\n')}
    for package in tomllib.loads((src / "Cargo.lock").read_text())["package"]:
        if "source" not in package:
            continue
        if package["source"] != "registry+https://github.com/rust-lang/crates.io-index":
            raise ValueError(f"Unexpected dependency source for {package['name']}")
        name, version = package["name"], package["version"]
        if not name or any(c in name + version for c in ("/", "\\")) or name in (".", ".."):
            raise ValueError(f"Invalid registry package {name!r} {version!r}")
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
            if version.encode() not in rows[:-1]:
                continue
            row = rows[rows.index(version.encode()) + 1]
            info = read_object(row, cache)
            data = archive.read_bytes()
            if ((info.get("name"), info.get("vers"), info.get("cksum"))
                    != (name, version, package["checksum"])
                    or not compare_digest(sha256(data).hexdigest(), package["checksum"])):
                raise ValueError(f"Cargo.lock mismatch for {filename}")
            files[dest / filename] = data
            target = dest / "index" / key
            files[target] = files.get(target, b"") + row + b"\n"
            break
        else:
            raise ValueError(f"Missing crates.io sparse cache entry for {filename} in {registry}")
    return files


def prepare_registry(root, files):
    """Publish a complete registry under the lock. Check it again before reuse."""
    if not os.path.lexists(root):
        staging = Path(tempfile.mkdtemp(dir=root.parent, prefix="preparing-"))
        for name, data in files.items():
            path = staging / name
            path.parent.mkdir(parents=True, exist_ok=True)
            with path.open("xb") as out:
                out.write(data)
        subprocess.run(["git", "init", "-q"], cwd=staging, check=True, timeout=60)
        staging.rename(root)
    if root.is_symlink() or (root / ".git").is_symlink() or not (root / ".git").is_dir():
        raise ValueError(f"Invalid Sculta registry root {root}")
    directories = {p for file in files for p in file.parents}
    pending = set(files)
    for path in root.rglob("*"):
        name = path.relative_to(root)
        if name.parts[0] == ".git":
            continue
        if name in directories and path.is_dir() and not path.is_symlink():
            continue
        if (name not in files or path.is_symlink() or not path.is_file()
                or path.read_bytes() != files[name]):
            raise ValueError(f"Changed Sculta registry entry {path}")
        pending.remove(name)
    if pending:
        raise ValueError(f"Missing Sculta registry entry {root / min(pending)}")


@contextmanager
def locked_registry(src, cache, env):
    """Cargo keys unpacked crates by the absolute registry path. Give RCH a
    stable Git root for this lockfile, with one build at a time inside it.
    """
    files = registry_inputs(src, env)
    folder = Path(cache).resolve() / "registries"
    folder.mkdir(parents=True, exist_ok=True)
    root = folder / digest(src / "Cargo.lock")
    marker = root.with_suffix(".lock")
    if folder.is_symlink() or marker.is_symlink():
        raise ValueError(f"Unexpected link in Sculta registry {folder}")
    with marker.open("ab") as lock:
        if os.name == "nt":
            import msvcrt
            msvcrt.locking(lock.fileno(), msvcrt.LK_LOCK, 1)
        else:
            import fcntl
            fcntl.flock(lock, fcntl.LOCK_EX)
        prepare_registry(root, files)
        work = root / src.parent.name
        src.rename(work)
        try:
            yield root, work
        finally:
            work.rename(src)


def remote_worker(attempt):
    log = attempt / "stdout.log"
    result = read_object(log.read_bytes(), log)
    status = result.get("remote_exit_code")
    worker = result.get("worker_id")
    if (result.get("location") != "remote" or result.get("outcome") != "completed"
            or type(status) is not int or status != 0 or not isinstance(worker, str) or not worker):
        raise RuntimeError(f"Unverified remote Sculta build, see {attempt}")
    return worker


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
    managed = shutil.which("rch") is not None or os.getenv("RCH_REQUIRE_REMOTE") == "1"
    for note in sorted(folder.glob("*/sculta-build.json")):
        record = check(note.with_name(binary), revision, allow_unpinned)
        if record["revision"] != revision or record["tree"] != tree or record["host"] != host:
            raise ValueError(f"Wrong Sculta checkout in {note}")
        if not managed or record.get("worker"):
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
    env = dict(os.environ, CARGO_TARGET_DIR=str(src / "target"))
    start = perf_counter()
    if managed:
        with locked_registry(src, cache, env) as (root, work):
            env.update(CARGO_TARGET_DIR=str(work / "target"), RCH_DISABLE_TARGET_REUSE="1")
            command = ["rch", "--json", "exec", "--require-remote", "--", *command,
                       "--manifest-path", work.name + "/Cargo.toml", "--offline", "-j", "1"]
            run = subprocess.run(command, cwd=root, env=env, capture_output=True, timeout=3600)
    else:
        run = subprocess.run(command, cwd=src, env=env, capture_output=True, timeout=3600)
    (attempt / "stdout.log").write_bytes(run.stdout)
    (attempt / "stderr.log").write_bytes(run.stderr)
    record = dict(revision=revision, tree=tree, host=host, host_rustc=rust,
                  archive_sha256=sha256(archive).hexdigest(), lock_sha256=digest(src / "Cargo.lock"),
                  command=command, seconds=perf_counter()-start, exit=run.returncode)
    if managed:
        record["registry"] = str(root / "locked-registry")
    (attempt / "attempt.json").write_text(json.dumps(record, indent=2))
    if run.returncode:
        raise RuntimeError(f"Sculta build exited {run.returncode}, see {attempt}\n"
                           + run.stderr.decode(errors="replace")[-1200:])
    if managed:
        record["worker"] = remote_worker(attempt)
    exe = attempt / binary
    shutil.copy2(src / "target" / host / "release" / binary, exe)
    record["executable_sha256"] = digest(exe)
    # A simultaneous lookup must never see a partially written receipt.
    pending = attempt / "pending.json"
    with pending.open("x") as out:
        json.dump(record, out, indent=2)
    pending.rename(attempt / "sculta-build.json")
    return dict(check(exe, revision, allow_unpinned), reused=False)
