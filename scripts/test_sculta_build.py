"""Exercise the managed compiler cache without compiling Sculta or fetching crates."""
from concurrent.futures import ThreadPoolExecutor
from hashlib import sha256
import json
from pathlib import Path
import subprocess
from tempfile import TemporaryDirectory
from threading import Barrier
import unittest
from unittest.mock import patch

if __package__:
    from . import sculta_build as build
else:
    import sculta_build as build


class CompilerRegistry(unittest.TestCase):
    def setUp(self):
        temp = TemporaryDirectory()
        self.addCleanup(temp.cleanup)
        self.cache = Path(temp.name).resolve()
        self.env = {"CARGO_HOME": str(self.cache / "cargo")}
        registry = self.cache / "cargo/registry"
        self.index = registry / "index/index.crates.io-test/.cache/te/st/test"
        self.archives = registry / "cache/index.crates.io-test"
        self.index.parent.mkdir(parents=True)
        self.archives.mkdir(parents=True)
        self.lock = '[[package]]\nname = "local"\nversion = "0.1.0"\n'
        rows = []
        for version in ("1.2.3", "2.0.0"):
            archive = self.archives / f"test-{version}.crate"
            archive.write_bytes(version.encode())
            checksum = build.digest(archive)
            rows += [version, json.dumps(dict(name="test", vers=version, cksum=checksum))]
            self.lock += (f'[[package]]\nname = "test"\nversion = "{version}"\n'
                          'source = "registry+https://github.com/rust-lang/crates.io-index"\n'
                          f'checksum = "{checksum}"\n')
        self.index.write_bytes(("\0".join(rows) + "\0").encode())
        self.expected = ("\n".join(rows[1::2]) + "\n").encode()
        run = subprocess.run

        def offline(args, **kwargs):
            if args[0] == "git":
                return run(args, **kwargs)
            self.assertEqual(args, ["cargo", "fetch", "--locked"])
            return subprocess.CompletedProcess(args, 0, stderr=b"fixture")

        self.enterContext(patch.object(build.subprocess, "run", side_effect=offline))

    def source(self, key, lock=None):
        src = self.cache / ("build-" + key) / "source"
        src.mkdir(parents=True)
        (src / "Cargo.lock").write_bytes((self.lock if lock is None else lock).encode())
        return src

    def attempt(self, key, lock=None, barrier=None, interrupt=False):
        src = self.source(key, lock)
        if barrier:
            barrier.wait(timeout=10)
        with build.locked_registry(src, self.cache, self.env) as (root, work):
            self.assertEqual(list(root.glob("build-*")), [work])
            self.assertFalse((work / "target").exists())
            (work / "target").mkdir()
            (work / "target/output").write_text(key)
            reg = root / "locked-registry"
            index = reg / "index/te/st/test"
            self.assertEqual(index.read_bytes(), self.expected)
            if interrupt:
                raise InterruptedError
        self.assertEqual((src / "target/output").read_text(), key)
        self.assertEqual((src.parent / "fetch.log").read_bytes(), b"fixture")
        return reg, index.stat().st_ino, index.stat().st_mtime_ns

    def test_retry_shares_only_registry_for_exact_lock(self):
        with self.assertRaises(InterruptedError):
            self.attempt("one", interrupt=True)
        reg, inode, modified = self.attempt("two")
        self.assertEqual(reg.parent.name, sha256(self.lock.encode()).hexdigest())
        self.assertEqual((reg, inode, modified), self.attempt("three"))
        self.assertNotEqual(reg, self.attempt("other", self.lock + "\n")[0])
        self.assertEqual((self.cache / "build-one/source/target/output").read_text(), "one")

    def test_parallel_attempts_share_one_complete_registry(self):
        start = Barrier(2)
        with ThreadPoolExecutor(2) as pool:
            before, after = pool.map(lambda key: self.attempt(key, barrier=start), ("a", "b"))
        self.assertEqual(before, after)

    def test_changed_registry_is_preserved_and_refused(self):
        paths = ("locked-registry/test-1.2.3.crate", "locked-registry/index/te/st/test",
                 ".cargo/config.toml", ".cargo/config")
        for n, name in enumerate(paths):
            with self.subTest(name=name):
                key = str(n)
                lock = self.lock + f"# {key}\n"
                reg, _, _ = self.attempt(key, lock)
                path = reg.parent / name
                path.write_bytes(b"changed")
                with self.assertRaisesRegex(ValueError, "Changed Sculta registry"):
                    self.attempt(key + "b", lock)
                self.assertEqual(path.read_bytes(), b"changed")

    def test_incomplete_registry_and_link_are_refused(self):
        reg, _, _ = self.attempt("one")
        index = reg / "index/te/st/test"
        saved = self.cache / "saved"
        index.rename(saved)
        with self.assertRaisesRegex(ValueError, "Missing Sculta registry"):
            self.attempt("two")
        index.symlink_to(saved)
        with self.assertRaisesRegex(ValueError, "Changed Sculta registry"):
            self.attempt("three")

    def test_bad_sparse_rows_and_archives_never_publish(self):
        src = self.source("bad")
        original = self.index.read_bytes()
        self.index.write_bytes(original.replace(b'"name": "test"', b'"name": "wrong"'))
        with self.assertRaisesRegex(ValueError, "Cargo.lock mismatch"):
            build.registry_inputs(src, self.env)
        self.index.write_bytes(b"1.2.3\0unfinished\0")
        with self.assertRaisesRegex(ValueError, "Invalid JSON in .*test"):
            build.registry_inputs(src, self.env)
        self.index.write_bytes(original)
        (self.archives / "test-1.2.3.crate").write_bytes(b"changed")
        with self.assertRaisesRegex(ValueError, "Cargo.lock mismatch"):
            self.attempt("bad-archive")
        self.assertFalse((self.cache / "registries").exists())

    def test_failure_during_preparation_leaves_published_path_free(self):
        src = self.source("first")
        files = build.registry_inputs(src, self.env)
        root = self.cache / "registries" / build.digest(src / "Cargo.lock")
        root.parent.mkdir()
        with patch.object(build.subprocess, "run", side_effect=InterruptedError):
            with self.assertRaises(InterruptedError):
                build.prepare_registry(root, files)
        self.assertFalse(root.exists())
        self.assertEqual(self.attempt("second")[0].parent, root)

    def test_require_a_completed_remote_build_with_a_worker(self):
        log = self.cache / "stdout.log"
        good = dict(location="remote", outcome="completed", remote_exit_code=0, worker_id="example")
        log.write_text(json.dumps(good))
        self.assertEqual(build.remote_worker(self.cache), "example")
        for change in (dict(location="local"), dict(outcome="failed"), dict(worker_id=None),
                       dict(remote_exit_code=False), dict(remote_exit_code=1)):
            log.write_text(json.dumps(good | change))
            with self.assertRaisesRegex(RuntimeError, "Unverified remote"):
                build.remote_worker(self.cache)
        for invalid in (b"[]", b"{"):
            log.write_bytes(invalid)
            with self.assertRaisesRegex(ValueError, "stdout.log"):
                build.remote_worker(self.cache)


if __name__ == "__main__":
    unittest.main()
