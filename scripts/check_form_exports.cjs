// Use the real Wasm interface on the exact same editable requests as the CLI.
// node scripts/check_form_exports.cjs MODULE REQUESTS NEW_DIRECTORY [VALIDATOR] [--tapes-only]
'use strict';
const fs = require('node:fs');
const path = require('node:path');
const assert = require('node:assert/strict');
const hash = bytes => require('node:crypto').createHash('sha256').update(bytes).digest('hex');
const args = process.argv.slice(2);
const tapesOnly = args.at(-1) === '--tapes-only';
if (tapesOnly) args.pop();
assert(args.length === 3 || args.length === 4, 'expected MODULE REQUESTS NEW_DIRECTORY [VALIDATOR] [--tapes-only]');
const [modulePath, inputs, dir, validatorPath] = args;
const fp = require(path.resolve(modulePath));
const validator = require(validatorPath ? path.resolve(validatorPath) : 'gltf-validator');
const expected = JSON.parse(fs.readFileSync(path.join(__dirname, '../assets/body.json')));
const poses = ['stand', 'seated', 'reach', 'squat', 'a-pose', 't-pose', 'drive', 'piano', 'violin', 'plie'];
const motions = ['squat', 'reach', 'wave', 'plie', 'prep', 'piano', 'violin', 'drive', 'walk'];
const save = (file, buf) => fs.writeFileSync(path.join(dir, file), buf, {flag: 'wx'});

// Reuse the exact decimals supplied to a web client. A tape on the arm
// can be much smaller than the largest ring in the same plane.
function replayTapes(model, measurements) {
    let replayed = 0;
    for (const site of measurements.sections) {
        const cut = JSON.parse(model.section('fitted_bind', JSON.stringify(site.plane), true));
        assert.equal(cut.schema, 'frankenpeople.section/1');
        for (const key of ['id', 'model', 'basis_sha256', 'posture']) {
            assert.equal(cut[key], measurements[key], site.name+' '+key);
        }
        assert.equal(cut.frame, 'fitted_bind');
        assert.equal(cut.pose, null);
        assert.equal(cut.units, 'm');
        assert.equal(cut.axes, 'X left, Y posterior, Z up');
        assert.deepEqual(cut.section.plane, site.plane, site.name);
        if (site.ring === null) {
            assert(site.reason, site.name);
            continue;
        }
        assert.equal(cut.section.open_components, 0, site.name);
        assert.deepEqual(cut.section.rings.filter(r => r.contains_origin), [site.ring], site.name);
        replayed++;
    }
    return {planes: measurements.sections.length, replayed};
}

async function verify(file, bytes, request, failed) {
    save(file, bytes);
    const report = await validator.validateBytes(bytes, {maxIssues: 100});
    const {numErrors, numWarnings, messages} = report.issues;
    const evidence = {file, request, sha256:hash(bytes), bytes:bytes.length, numErrors, numWarnings,
        messages:messages.filter(m=>m.severity<2).slice(0,3)};
    console.log(JSON.stringify(evidence));
    if (numErrors || numWarnings) failed.push(file);
    return evidence;
}

async function run() {
    fs.mkdirSync(dir);
    const failed = [];
    const capabilities = JSON.parse(fp.capabilities());
    assert.equal(capabilities.basis_sha256, expected.sha256);
    let moduleHash;
    if (tapesOnly) {
        assert.equal(capabilities.reference_pose, 'fitted_bind');
        const {dir, name} = path.parse(path.resolve(modulePath));
        moduleHash = hash(fs.readFileSync(path.join(dir, name+'_bg.wasm')));
    }
    for (const name of ['adult', 'woman', 'short', 'tall', 'muscular', 'child', 'boy']) {
        const original = JSON.parse(fs.readFileSync(path.join(inputs, name+'.json')));
        const request = original.person.request;
        const model = new fp.Model(JSON.stringify(request));
        try {
            const info = JSON.parse(model.inspect());
            assert.equal(info.person.id, original.person.id);
            assert.equal(info.fit.model, original.fit.model);
            assert.equal(info.fit.basis_sha256, original.fit.basis_sha256);
            for (const field of ['height_m','mass_proxy_kg','waist_loop_m','leg_length_m']) {
                assert(Math.abs(info.fit[field]-original.fit[field]) < 1e-8, field);
            }
            if (tapesOnly) {
                const frame = capabilities.reference_pose;
                const artifact = await verify(name+'.glb', model.pose(frame), request, failed);
                // All four reports come from this same live model. Keep the
                // unmodified joint response and its call argument together.
                const capture = {
                    source:'fp-wasm', name, frame, wasm_sha256:moduleHash, artifact, info,
                    joints:JSON.parse(model.joints(frame)),
                    compact:JSON.parse(model.measure(false)), detailed:JSON.parse(model.measure(true))
                };
                save(name+'.json', JSON.stringify(capture));
                console.log(JSON.stringify({name, ...replayTapes(model, capture.detailed)}));
                continue;
            }
            save(name+'.json', JSON.stringify(info));
            for (const pose of ['fitted_bind', ...poses]) {
                const key = name+'-'+pose;
                const file = key+'.glb';
                await verify(file, model.pose(pose), request, failed);
                save(key+'.obj', model.obj(pose));
                save(key+'.json', model.joints(pose));
            }
            for (const motion of motions) {
                const file = name+'-'+motion+'-motion.glb';
                await verify(file, model.animate(motion, 2.5, 24), request, failed);
            }
        } finally {
            model.free();
        }
    }
    assert.deepEqual(failed, []);
}
run().catch(e => {console.error(e); process.exitCode=1;});
