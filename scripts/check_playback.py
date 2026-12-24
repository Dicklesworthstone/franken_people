"""Reopen native and Wasm animations and check every sampler against the source clip.

Run with a fresh output directory. Requires Node, the Node Wasm binding,
gltf-validator, Three.js, a pre-note reader, and the separately built fp-mbd.
Keeps each command, original bytes, digest and result, including failures.
"""
import argparse
from fractions import Fraction
from math import ceil
from hashlib import file_digest, sha256
from hmac import compare_digest
import json
from pathlib import Path
import struct
import subprocess
from time import monotonic
import sys


FIXTURE = Path(__file__).resolve().parents[1]/"crates/fp-cli/tests/playback_clip.json"
THREE = Path(__file__).resolve().parents[2]/"franken_threed/upstream/three.js"


def unique(pairs):
    result = {}
    for key, value in pairs:
        assert key not in result, f"duplicate key {key}"
        result[key] = value
    return result


def read(data):
    try:
        return json.loads(data.decode("utf-8"), object_pairs_hook=unique,
                          parse_constant=lambda k: int(k))
    except ValueError as error:
        raise AssertionError("invalid UTF-8 JSON") from error


def indexed(items, index):
    if isinstance(index, bool) or not isinstance(index, int) or not 0 <= index < len(items):
        raise AssertionError("invalid animation index")
    return items[index]


def clock(clip, fps):
    # Compute times in the decimal clock of the input. The cases below
    # deliberately avoid ambiguous subdivisions at binary round-off.
    keys = [Fraction(str(key["time_s"])) for key in clip["keys"]]
    assert len(keys) > 1 and keys[0] == 0
    times = [0.]
    for a, b in zip(keys, keys[1:]):
        assert a < b
        n = ceil((b-a)*fps)
        times.extend(float(a + (b-a)*j/n) for j in range(1, n+1))
    return times


def unpack(data):
    assert struct.unpack_from("<4sII", data) == (b"glTF", 2, len(data)), "GLB header"
    size, kind = struct.unpack_from("<I4s", data, 12)
    assert kind == b"JSON" and size % 4 == 0 and 28+size <= len(data), "JSON chunk"
    raw = data[20:20+size]
    obj = raw.rstrip(b" ")
    assert obj.endswith(b"}") and len(raw)-len(obj) < 4, "JSON padding"
    doc = read(raw)
    assert doc["asset"]["version"] == "2.0"
    length, kind = struct.unpack_from("<I4s", data, 20+size)
    assert kind == b"BIN\x00" and length % 4 == 0 and 28+size+length == len(data), "BIN chunk"
    buffer, = doc["buffers"]
    used = buffer["byteLength"]
    assert "uri" not in buffer and 0 <= length-used < 4 and not any(data[28+size+used:]), "buffer"
    return doc, memoryview(data)[28+size:28+size+used]


def check_clock(doc, binary, times):
    packed = struct.pack(f"<{len(times)}f", *times)
    anim, = doc["animations"]
    samplers = anim["samplers"]
    assert samplers and {x["sampler"] for x in anim["channels"]} == set(range(len(samplers)))
    for index in {s["input"] for s in samplers}:
        acc = indexed(doc["accessors"], index)
        assert acc["type"] == "SCALAR" and acc["componentType"] == 5126
        assert "sparse" not in acc and acc["count"] == len(times), "sample count"
        view = indexed(doc["bufferViews"], acc["bufferView"])
        assert view["buffer"] == 0 and view.get("byteStride", 4) == 4
        offset = view.get("byteOffset", 0)
        end = offset + view["byteLength"]
        start = offset + acc.get("byteOffset", 0)
        assert start % 4 == 0 and 0 <= offset <= start < start+len(packed) <= end <= len(binary)
        assert binary[start:start+len(packed)] == packed, "wrong sample time"
    return len(samplers)


def expect(clip, fit, fps, source=None):
    saved = source is not None
    if not saved:
        source = dict(kind="bare", model=None, basis_sha256=None, fps=None, fit_id=None)
    times = clock(clip, fps)
    return dict(fit, source=source, fps=fps, samples=len(times), duration_s=times[-1],
                frame="right-handed, +X anatomical left, -Y anterior, +Z up", gltf_m="[X,Z,-Y]",
                grid="keys_and_substeps", scope="kinematics_only", inherited_evidence=False,
                clip_edited=False if saved else None,
                retargeted=fit["fit_id"] != source["fit_id"] if saved else None,
                rate_changed=fps != source["fps"] if source["fps"] is not None else None)


def verify(fields, note, playback):
    assert fields.get("note") == note, "changed note"
    assert fields["playback"].keys() == playback.keys()
    for key, value in playback.items():
        actual = fields["playback"][key]
        # Preserve JSON types at every depth, including source clock fields.
        assert json.dumps(actual, sort_keys=True, allow_nan=False) == json.dumps(
            value, sort_keys=True, allow_nan=False), f"wrong {key}"
    assert not {"loads", "force_n", "injury", "report"}.intersection(fields), "inherited report"


def check_file(data, clip, playback):
    doc, binary = unpack(data)
    extras = doc["asset"]["extras"]
    assert extras["id"] == playback["fit_id"], "wrong fit"
    assert extras["model"] == playback["model"] and extras["shapeBasis"] == playback["basis_sha256"]
    verify(extras, clip.get("note"), playback)
    return check_clock(doc, binary, clock(clip, playback["fps"]))


def damage(data, clip, playback, other):
    """Probe the reader with broken versions of a real retargeted export."""
    errors = []

    def reject(name, sample, reason):
        try:
            check_file(sample, clip, playback)
        except AssertionError as error:
            assert reason in str(error), (name, str(error))
            errors.append(name)
        else:
            raise AssertionError("accepted " + name)

    doc, binary = unpack(data)
    size, = struct.unpack_from("<I", data, 12)
    tail = data[20+size:]

    def edit(name, job, reason):
        copy = read(data[20:20+size])
        raw = job(copy["asset"]["extras"])
        if not isinstance(raw, bytes):
            raw = json.dumps(copy, ensure_ascii=False).encode()
        raw += b" "*(-len(raw) % 4)
        header = struct.pack("<4sIII4s", b"glTF", 2, 20+len(raw)+len(tail), len(raw), b"JSON")
        reject(name, header+raw+tail, reason)

    reject("truncated", data[:-4], "GLB header")
    edit("no warning", lambda x: x.pop("note"), "changed note")
    edit("warning in unrelated field", lambda x: x.update(other=x.pop("note")), "changed note")
    edit("changed warning", lambda x: x.update(note="no limitation"), "changed note")
    edit("changed fit", lambda x: x.update(id=other), "wrong fit")
    edit("changed source", lambda x: x["playback"]["source"].update(fit_id=playback["fit_id"]), "wrong source")
    edit("as original", lambda x: x["playback"].update(retargeted=False), "wrong retargeted")
    edit("numeric flag", lambda x: x["playback"].update(retargeted=1), "wrong retargeted")
    edit("inherited data", lambda x: x["playback"].update(inherited_evidence=True), "wrong inherited_evidence")
    raw = data[20:20+size].replace(b'"note":', b'"n\\u006fte":"other","note":', 1)
    edit("duplicate warning", lambda x: raw, "duplicate key note")
    space = (-len(raw)) % 4
    edit("extra padding", lambda x: raw+b" "*(space+4), "JSON padding")
    acc = doc["accessors"][doc["animations"][0]["samplers"][0]["input"]]
    at = 28+size+doc["bufferViews"][acc["bufferView"]].get("byteOffset", 0)
    changed = bytearray(data)
    changed[at+acc.get("byteOffset", 0)+4] ^= 1
    reject("changed second time", changed, "wrong sample time")
    return errors


def only_note(before, after, note):
    a, x = unpack(before)
    b, y = unpack(after)
    assert b["asset"]["extras"].pop("note") == note
    assert a == b, "another field changed"
    assert x == y, "binary payload changed"


# Keep Node out of the oracle. It just binds a request, calls public methods
# and saves the returned bytes. The validator has no knowledge of our extras.
NODE = r"""
const fs=require("node:fs");
const [modulePath, request, source, method, fps, target]=process.argv.slice(1);
const model=new (require(modulePath).Model)(fs.readFileSync(request,"utf8"));
try {
    const bytes=model[method](fs.readFileSync(source,"utf8"),1,Number(fps));
    fs.writeFileSync(target,bytes,{flag:"wx"});
} catch (error) {
    console.error(String(error));
    process.exitCode=2;
} finally {
    model.free();
}
"""
VALIDATE = r"""
const fs=require("node:fs");
const [validator, file]=process.argv.slice(1);
require(validator).validateBytes(new Uint8Array(fs.readFileSync(file))).then(r=>{
    console.log(JSON.stringify(r.issues));
    if (r.issues.numErrors || r.issues.numWarnings) process.exitCode=1;
});
"""

# Use the upstream animation player unchanged. It never reads or
# interprets FrankenPeople's motion warnings. Play the four-weight
# inspection export so no browser, texture decoders or lights are needed.
PLAY = r"""
import {readFileSync} from 'node:fs';
import {pathToFileURL} from 'node:url';
const [root, file] = process.argv.slice(1);
const load = path => import(pathToFileURL(root+'/'+path).href);
const T = await load('build/three.module.js');
const {GLTFLoader} = await load('examples/jsm/loaders/GLTFLoader.js');
const data = readFileSync(file);
const glb = data.buffer.slice(data.byteOffset, data.byteOffset+data.byteLength);
const {scene, animations} = await new GLTFLoader().parseAsync(glb, '');
if (animations.length !== 1) throw Error('expected one animation');
const [clip] = animations;
const mixer = new T.AnimationMixer(scene);
const action = mixer.clipAction(clip);
action.setLoop(T.LoopOnce, 1);
action.clampWhenFinished = true;
action.play();
function at(t) {
    mixer.setTime(t);
    scene.updateMatrixWorld(true);
    const values = [];
    scene.traverse(o => { if (o.isBone) values.push(...o.matrixWorld.elements); });
    if (!values.length || !values.every(Number.isFinite)) throw Error('missing or invalid joints');
    return values;
}
const start = at(0);
const changed = new Set();
for (let k=1; k<=4; k++) {
    const now = at(clip.duration*k/4);
    for (let i=0; i<now.length; i++)
        if (Math.abs(now[i]-start[i])>1e-6) changed.add(Math.floor(i/16));
}
console.log(JSON.stringify({three:T.REVISION, tracks:clip.tracks.length, duration_s:clip.duration,
                            bones:start.length/16, moving_bones:changed.size}));
"""


def save(path, value):
    with path.open("xb") as out:
        out.write(json.dumps(value, allow_nan=False).encode() + b"\n")


def digest(path):
    with path.open("rb") as f:
        return file_digest(f, "sha256").hexdigest()


class Run:
    def __init__(self, opts):
        self.opts = opts
        self.root = opts.out.resolve()
        self.root.mkdir(parents=True)
        self.log = self.root / "events.jsonl"
        self.test = None

    def record(self, **row):
        with self.log.open("a") as f:
            print(json.dumps(row, allow_nan=False), file=f)

    def call(self, name, command, code=0):
        self.test = name
        start = monotonic()
        p = subprocess.run(command, cwd=self.root, capture_output=True, timeout=3600)
        for ext, buf in (("stdout", p.stdout), ("stderr", p.stderr)):
            with (self.root / (name+"."+ext)).open("xb") as f:
                f.write(buf)
        self.record(test=name, command=[str(k) for k in command], exit=p.returncode,
                    expected=code, elapsed_s=monotonic()-start)
        assert p.returncode == code, (name, p.returncode, p.stderr[-320:])
        return p.stderr if code else p.stdout

    def cli(self, name, *args, error=None, legacy=False):
        exe = self.opts.legacy if legacy else self.opts.people
        out = read(self.call(name, [exe, *args, "--json"], 2 if error else 0))
        assert out["ok"] is (error is None), (name, out)
        if error:
            assert out["error"]["code"] == error, (name, out)
            return out["error"]
        return out["data"]

    def node(self, name, source, request, fps, portrait=False, error=None):
        method = "animate_portrait" if portrait else "animate"
        path = self.root / (name+".glb")
        result = self.call(name, ["node", "-e", NODE, self.opts.binding,
                                  request, source, method, str(fps), path], 2 if error else 0)
        if error:
            assert not path.exists() and error in result.decode(), (name, result)
        return path

    def reopen(self, path, clip, pb, representation=None):
        data = path.read_bytes()
        count = check_file(data, clip, pb)
        if representation is not None:
            doc, _ = unpack(data)
            first = doc["meshes"][0]
            groups = {k for k in first["primitives"][0]["attributes"] if k.startswith("WEIGHTS_")}
            if representation == "person":
                assert first["name"] == "body" and groups == {"WEIGHTS_0"}
                assert doc["asset"]["extras"]["portrait"]
            else:
                assert representation == "full" and first["name"] == "Fitted surface"
                assert groups == {"WEIGHTS_0", "WEIGHTS_1", "WEIGHTS_2"}
                assert doc["asset"]["extras"]["weights"] == "all_nine"
        self.record(file=path.name, sha256=sha256(data).hexdigest(), samplers=count, published=True,
                    representation=representation,
                    warning_bytes=len(clip.get("note", "").encode()), playback=pb,
                    warning_field="asset.extras.note" if "note" in clip else None)
        print("ok", path.name, count, "samplers", pb["samples"], "frames", flush=True)

    def play(self, path, duration_s):
        before = digest(path)
        result = read(self.call(path.stem+"-player", ["node", "--input-type=module", "-e",
                                                       PLAY, self.opts.three, path]))
        assert result["tracks"] > 0 and 0 < result["moving_bones"] <= result["bones"]
        assert struct.pack("<f", duration_s) == struct.pack("<f", result["duration_s"])
        assert compare_digest(before, digest(path))
        self.record(player=result, path=path.name, sha256=before)

    def native(self, name, who, file, fps, target, command="animate", options=()):
        path = self.root / target
        data = self.cli(name, command, *who, "--clip", file, "--fps", str(fps), *options, "-o", path)
        receipt = data["artifact"]
        assert receipt["published"] is True and compare_digest(receipt["sha256"], digest(path))
        assert receipt["bytes"] == path.stat().st_size
        self.record(writer=name, published=receipt["published"], sha256=receipt["sha256"])
        return data


def cases(run):
    out = run.root
    adult = "34 year old male, height 5'11, weight 185 pounds, 12% body fat, long legs"
    who = [adult]
    other = ["--example", "woman"]
    a = run.cli("source", "inspect", *who)
    b = run.cli("target", "inspect", *other)

    def identity(label, info):
        save(out/(label+".json"), info["person"]["request"])
        return dict(model=info["fit"]["model"], basis_sha256=info["fit"]["basis_sha256"],
                    fit_id=info["person"]["id"])

    initial = identity("one", a)
    moved = identity("two", b)
    assert moved["fit_id"] != initial["fit_id"]
    run.record(source=initial, target=moved)
    prop = run.cli("clip-schema", "schema", "clip")["properties"]["note"]
    assert prop["maxLength"] == prop["x-maxUtf8Bytes"] == 2000
    assert run.cli("limits", "capabilities")["limits"]["note_utf8_bytes"] == 2000

    def series(name, clip):
        bare = name+".json"
        timeline = name+"-motion.json"
        warning = clip["note"]
        save(out/bare, clip)
        native = run.native(name+"-saved", who, bare, 10, timeline)
        pb = expect(clip, initial, 10)
        verify(native, warning, pb)
        doc = read((out/timeline).read_bytes())
        assert doc["schema"] == "frankenpeople.motion/1" and doc["fps"] == 10
        assert doc["clip"]["note"] == warning and doc["request"] == a["person"]["request"]
        for key, saved in zip(clip["keys"], doc["clip"]["keys"], strict=True):
            assert key["time_s"] == saved["time_s"]
            for channel, value in key["pose"].items():
                assert saved["pose"][channel] == value, f"changed {channel}"
        assert doc["basis_sha256"] == initial["basis_sha256"] and doc["model"] == initial["model"]
        verify(doc["report"], warning, pb)
        pin = dict(initial, kind="motion_document", fps=10)
        forged = dict(doc, report=dict(note="discard this", force_n=1., inherited_evidence=True))
        unpinned = {k: v for k, v in forged.items() if k not in ("model", "basis_sha256")}
        save(out/(name+"-edited.json"), forged)
        save(out/(name+"-unpinned.json"), unpinned)
        for test, filename, where, req, fps, expected in [
            ("bare", bare, who, "one.json", 10, pb),
            ("reopen", timeline, who, "one.json", 10, expect(clip, initial, 10, pin)),
            ("unpinned", name+"-unpinned.json", who, "one.json", 10,
             expect(clip, initial, 10, dict(pin, model=None, basis_sha256=None))),
            ("retarget", name+"-edited.json", other, "two.json", 20, expect(clip, moved, 20, pin)),
        ]:
            label = name+"-"+test
            for command in ("animate", "portrait"):
                key = label+"-"+command
                record = run.native(key, where, filename, fps, key+".glb", command)
                verify(record, warning, expected)
                path = out/(key+".glb")
                run.reopen(path, clip, expected)
                web = run.node(key+"-node", filename, req, fps, command == "portrait")
                run.reopen(web, clip, expected)
                if test == "bare":
                    run.call(key+"-reader", ["node", "-e", VALIDATE, run.opts.validator, path])
                    run.call(key+"-node-reader", ["node", "-e", VALIDATE, run.opts.validator, web])
                    if command == "animate":
                        for motion in (path, web):
                            run.play(motion, expected["duration_s"])
                    if name == "short" and command == "animate":
                        only_note((out/"plain-node.glb").read_bytes(), web.read_bytes(), warning)
                if test == "retarget":
                    for f in (path, web):
                        run.record(file_damaged=f.name, rejected=damage(f.read_bytes(), clip, expected,
                                                                        initial["fit_id"]))
            # Check actual binary readback separately from the publication decision.
            target = out/(label+"-detail.glb")
            detail = run.cli(label+"-dry", "animate", *where, "--clip", filename,
                             "--fps", str(fps), "--detail", "person", "--dry-run", "-o", target)
            verify(detail, warning, expected)
            assert detail["artifact"]["published"] is False and not target.exists()
            run.record(writer=label+"-dry", published=False, mode="dry_run", playback=expected,
                       sha256=detail["artifact"]["sha256"])
            for variant, options in [("person", ["--detail", "person"]), ("full", ["--full-weights"])]:
                key = label+"-"+variant
                path = target if variant == "person" else out/(key+".glb")
                record = run.native(key, where, filename, fps, path.name, options=options)
                verify(record, warning, expected)
                if variant == "person":
                    assert compare_digest(record["artifact"]["sha256"], detail["artifact"]["sha256"])
                run.reopen(path, clip, expected, variant)
                if test == "bare":
                    run.call(key+"-reader", ["node", "-e", VALIDATE, run.opts.validator, path])
                if test == "retarget":
                    run.record(file_damaged=path.name, rejected=damage(path.read_bytes(), clip, expected,
                                                                     initial["fit_id"]))
            refused = out/(label+"-unsupported.glb")
            run.cli(label+"-unsupported", "animate", *where, "--clip", filename, "--fps", str(fps),
                    "--detail", "person", "--full-weights", "-o", refused, error="invalid_format")
            assert not refused.exists()
            run.record(writer=label+"-unsupported", published=False, mode="unsupported",
                       error="invalid_format")
        bad = name+"-bad-pin.json"
        save(out/bad, dict(doc, model="frankenpeople.body/1"))
        run.cli(name+"-pin", "animate", *who, "--clip", bad, error="model_mismatch")
        run.node(name+"-pin-node", bad, "one.json", 10, error="model_mismatch")

    clip = read(FIXTURE.read_bytes())
    simple = {"keys": clip["keys"]}
    save(out/"legacy.json", clip)
    rejected = run.cli("legacy", "animate", *who, "--clip", "legacy.json",
                       error="invalid_json", legacy=True)
    assert "unknown field" in rejected["message"] and "note" in rejected["message"]
    for label, value, reason in [
        ("plain", simple, None),
        ("ascii", dict(simple, note="x"*2000), None),
        ("ascii-over", dict(simple, note="x"*2001), "invalid_clip"),
        ("accent", dict(simple, note="é"*1000), None),
        ("accent-over", dict(simple, note="é"*1001), "invalid_clip"),
        ("emoji", dict(simple, note="🌍"*500), None),
        ("emoji-over", dict(simple, note="🌍"*501), "invalid_clip"),
        ("unpaired", dict(simple, note="\ud800"), "invalid_json"),
        ("duplicate", dict(simple, note="one"), "invalid_json"),
    ]:
        file = label+".json"
        raw = json.dumps(value, ensure_ascii=True).encode()
        if label == "duplicate":
            raw = raw[:-1]+b', "n\\u006fte":"two"}'
        with (out/file).open("xb") as f:
            f.write(raw)
        result = run.cli(label, "animate", *who, "--clip", file, "--fps", "10", error=reason)
        web = run.node(label+"-node", file, "one.json", 10, error=reason)
        if not reason:
            pb = expect(value, initial, 10)
            verify(result, value.get("note"), pb)
            run.reopen(web, value, pb)
    series("short", clip)
    fall = read(run.call("solver", [run.opts.solver, adult, "--fall", "slump", "--seconds", "3",
                                     "--fps", "8", "--clip", "fall-source.json"]))
    data = read((out/"fall-source.json").read_bytes())
    assert fall["qualification"] and fall["qualification"] == data["note"]
    assert fall["model"] == initial["model"] and len(data["keys"]) == len(fall["instants"])
    assert fall["person"] == adult and fall["clip"] is not None and fall["ok"]
    assert [x["time_s"] for x in fall["instants"]] == [k["time_s"] for k in data["keys"]]
    run.record(solver_ok=fall["ok"], solver_warning=data["note"], keys=len(data["keys"]),
               clip_sha256=digest(out/"fall-source.json"), seconds=data["keys"][-1]["time_s"])
    series("fall", data)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    for name in ("people", "binding", "out"):
        parser.add_argument(name, type=Path)
    for name in ("solver", "legacy", "validator"):
        parser.add_argument("--"+name, required=True, type=Path)
    parser.add_argument("--three", type=Path, default=THREE)
    opts = parser.parse_args()
    for name, p in vars(opts).items():
        setattr(opts, name, p.resolve(strict=name != "out"))
    run = Run(opts)
    wasm = opts.binding.with_name(opts.binding.stem+"_bg.wasm")
    inputs = [opts.people, opts.solver, opts.binding, wasm, opts.legacy, FIXTURE, Path(__file__)]
    inputs += [p.with_suffix(".elf") for p in inputs[:2] if p.with_suffix(".elf").exists()]
    inputs += [opts.three/p for p in ("build/three.module.js", "build/three.core.js",
                                      "examples/jsm/loaders/GLTFLoader.js")]
    start = monotonic()
    run.record(inputs={str(p): digest(p) for p in inputs}, argv=sys.argv,
               units="metres, seconds, kilograms, radians except angles_deg")
    try:
        cases(run)
    except Exception as exc:
        run.record(exit=1, failure=str(exc), case=run.test, elapsed_s=monotonic()-start)
        raise
    rows = [read(line) for line in run.log.read_bytes().splitlines()]
    assert sum("samplers" in row and not row.get("representation") for row in rows) == 36
    assert sum(row.get("representation") == "full" for row in rows) == 8
    assert sum(row.get("representation") == "person" for row in rows) == 8
    assert sum(row.get("mode") == "dry_run" for row in rows) == 8
    assert sum(row.get("mode") == "unsupported" for row in rows) == 8
    assert sum("player" in row for row in rows) == 4
    assert sum(len(row.get("rejected", [])) for row in rows) == 144
    run.record(exit=0, elapsed_s=monotonic()-start, reopened=52, damage_rejected=144,
               commands=sum("command" in row for row in rows),
               detailed_dry_runs=8, published_detail=8, full_weights=8,
               unsupported_refusals=8, player_replays=4, solver_replays=24)
    print("Verified both sources and their exported clocks.", flush=True)


if __name__ == "__main__":
    if not __debug__:
        sys.exit("Enable assertions for playback checks.")
    main()
