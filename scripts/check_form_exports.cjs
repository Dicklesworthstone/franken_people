// Use the real Wasm interface on the exact same editable requests as the CLI.
// node scripts/check_form_exports.cjs MODULE REQUESTS NEW_DIRECTORY [VALIDATOR]
'use strict';
const fs = require('node:fs');
const path = require('node:path');
const assert = require('node:assert/strict');
const hash = bytes => require('node:crypto').createHash('sha256').update(bytes).digest('hex');
const [modulePath, inputs, dir, validatorPath] = process.argv.slice(2);
const fp = require(path.resolve(modulePath));
const validator = require(validatorPath ? path.resolve(validatorPath) : 'gltf-validator');
const expected = JSON.parse(fs.readFileSync(path.join(__dirname, '../assets/body.json')));
const poses = ['stand', 'seated', 'reach', 'squat', 'a-pose', 't-pose', 'drive', 'piano', 'violin', 'plie'];
const motions = ['squat', 'reach', 'wave', 'plie', 'prep', 'piano', 'violin', 'drive', 'walk'];
const save = (file, buf) => fs.writeFileSync(path.join(dir, file), buf, {flag: 'wx'});

async function verify(file, bytes, request) {
    save(file, bytes);
    const report = await validator.validateBytes(bytes, {maxIssues: 100});
    const {numErrors, numWarnings, messages} = report.issues;
    const evidence = {file, request, sha256:hash(bytes), bytes:bytes.length, numErrors, numWarnings,
        messages:messages.filter(m=>m.severity<2).slice(0,3)};
    console.log(JSON.stringify(evidence));
    return numErrors === 0 && numWarnings === 0;
}

async function run() {
    fs.mkdirSync(dir);
    const failed = [];
    assert.equal(JSON.parse(fp.capabilities()).basis_sha256, expected.sha256);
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
            save(name+'.json', JSON.stringify(info));
            for (const pose of ['fitted_bind', ...poses]) {
                const key = name+'-'+pose;
                const file = key+'.glb';
                if (!await verify(file, model.pose(pose), request)) failed.push(file);
                save(key+'.obj', model.obj(pose));
                save(key+'.json', model.joints(pose));
            }
            for (const motion of motions) {
                const file = name+'-'+motion+'-motion.glb';
                if (!await verify(file, model.animate(motion, 2.5, 24), request)) failed.push(file);
            }
        } finally {
            model.free();
        }
    }
    assert.deepEqual(failed, []);
}
run().catch(e => {console.error(e); process.exitCode=1;});
