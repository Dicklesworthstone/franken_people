// Scale one synthetic build at fixed mass per cubic metre of stature.
// Compare two explicit controls at equal mass, then inspect the exported surfaces.
// node scripts/check_physiques.cjs MODULE MUSCULAR_JSON NEW_DIRECTORY [VALIDATOR]
'use strict';
const assert = require('node:assert/strict');
const {createHash} = require('node:crypto');
const fs = require('node:fs');
const path = require('node:path');
const [moduleFile, input, destination, validatorPath] = process.argv.slice(2);
const fp = require(path.resolve(moduleFile));
const validator = require(validatorPath ? path.resolve(validatorPath) : 'gltf-validator');
const original = JSON.parse(fs.readFileSync(input));
const ref = original.person.request;
const spans = ['chest_m', 'waist_m', ...['left', 'right'].flatMap(
    side => ['upper_arm_m', 'thigh_m', 'calf_m'].map(part => side+'.'+part))];
const poses = ['fitted_bind', 'stand', 'a-pose', 't-pose', 'seated', 'squat', 'reach'];
const write = (name, data) => fs.writeFileSync(path.join(destination, name), data, {flag:'wx'});

function checkJoints(model, pose, before) {
    const {landmarks, units} = JSON.parse(model.joints(pose));
    assert.equal(units, 'm');
    assert.equal(landmarks.length, 107);
    const lengths = landmarks.map((point, index) => {
        assert.equal(point.index, index);
        const span = point.tail_m.map((v, i) => v - point.head_m[i]);
        return Math.hypot(...span);
    });
    let drift = 0;
    if (before) {
        drift = Math.max(...lengths.map((x, i) => Math.abs(x - before[i])));
        assert(drift < 1e-9, pose+' joint span changed');
    }
    return {lengths, drift};
}

async function glb(stem, bytes, drift) {
    const file = stem+'.glb';
    write(file, bytes);
    const {issues} = await validator.validateBytes(bytes, {maxIssues:100});
    const {numErrors, numWarnings, messages} = issues;
    console.log(JSON.stringify({file, sha256:createHash('sha256').update(bytes).digest('hex'),
        numErrors, numWarnings, issues:messages.filter(x=>x.severity<2), max_joint_drift_m:drift}));
    if (numErrors || numWarnings) process.exitCode = 1;
}

async function run() {
    assert.equal(ref.muscularity, 1);
    assert.equal(ref.body_fat_percent, 9);
    assert.equal(ref.height_m, 1.88);
    assert.equal(ref.mass_kg, 107);
    fs.mkdirSync(destination);
    for (const u of [-0.001, 1.001]) {
        assert.throws(() => new fp.Model(JSON.stringify({...ref, muscularity:u})));
    }
    const reference = new Map();
    const scaling = [];
    for (const cm of [188, 165, 200]) {
        const height_m = cm/100;
        const mass_kg = ref.mass_kg * (height_m/ref.height_m)**3;
        const values = [];
        for (const [label, muscularity] of [['middle', .5], ['muscular', 1]]) {
            const key = label+'-'+cm;
            const body = new fp.Model(JSON.stringify({...ref, height_m, mass_kg, muscularity}));
            try {
                const info = JSON.parse(body.inspect());
                const measure = JSON.parse(body.measure(false));
                const v = measure.values;
                assert.equal(info.fit.basis_sha256, original.fit.basis_sha256);
                assert.equal(info.fit.model, original.fit.model);
                assert.equal(info.person.id, measure.id);
                assert.equal(info.fit.muscle_control, muscularity);
                assert.equal(info.fit.muscle_source, 'explicit');
                assert(Math.abs(v.height_m-height_m) < 1e-10);
                assert(Math.abs(v.mass_proxy_kg-mass_kg) < 1e-6);
                if (cm===188 && muscularity===1) assert.equal(info.person.id, original.person.id);
                const scaled = spans.map(k => {
                    assert(Number.isFinite(v[k]) && v[k]>0, key+' '+k);
                    return v[k]/height_m;
                });
                if (cm===188) reference.set(label, scaled);
                const errors = scaled.map((x,i) => x-reference.get(label)[i]);
                const residual = Math.max(...errors.map(Math.abs));
                const scale_error_by_site = Object.fromEntries(spans.map((k,i) => [k, errors[i]]));
                scaling.push({key, max_scale_error:residual, scale_error_by_site});
                console.log(JSON.stringify(scaling.at(-1)));
                values.push(v);
                write(key+'.json', JSON.stringify({info, measure, ...scaling.at(-1)}, null, 2));
                const bind = checkJoints(body, 'fitted_bind');
                for (const pose of poses) {
                    const tag = key+'-'+pose;
                    const {drift} = checkJoints(body, pose, bind.lengths);
                    write(tag+'.obj', body.obj(pose));
                    await glb(tag, body.pose(pose), drift);
                }
                if (muscularity===1) {
                    for (const clip of ['squat', 'wave', 'walk']) {
                        await glb(key+'-'+clip+'-motion', body.animate(clip, 2.5, 24), null);
                    }
                }
            } finally {
                body.free();
            }
        }
        const [a,b] = values;
        console.log(JSON.stringify({height_m, mass_kg, change_m:Object.fromEntries(spans.map(k=>[k,b[k]-a[k]]))}));
        for (const k of spans) {
            assert(k==='waist_m' ? b[k]<a[k] : b[k]>a[k], cm+' cm, '+k+': '+a[k]+' to '+b[k]);
        }
    }
    // Keep the original similarity test. Even when distinct height and
    // weight inputs give different proportions, save all exports and
    // per-site residuals so the motion and tape checks can still run.
    const failed = scaling.filter(row => !(row.max_scale_error < 1e-6));
    assert.equal(failed.length, 0, 'section scaling: '+failed.map(row=>row.key).join(', '));
}
run().catch(error => {console.error(error);process.exitCode=1;});
