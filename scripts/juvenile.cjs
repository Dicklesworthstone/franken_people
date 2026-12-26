// Export paired synthetic growth studies for check_juvenile.py.
// node scripts/juvenile.cjs out/js/fp_wasm.js out/growth
// node scripts/juvenile.cjs out/js/fp_wasm.js out/transitions --transitions
// node scripts/juvenile.cjs out/js/fp_wasm.js out/arm-controls --arm-controls
// node scripts/juvenile.cjs out/js/fp_wasm.js out/short-bends --bends
// node scripts/juvenile.cjs out/js/fp_wasm.js out/checked-bends --check-bends
// node scripts/juvenile.cjs out/js/fp_wasm.js out/checked-hips --check-hips
'use strict';

const assert = require('node:assert/strict');
const {spawnSync} = require('node:child_process');
const {createHash} = require('node:crypto');
const fs = require('node:fs');
const path = require('node:path');

const [modulePath, destination, variant] = process.argv.slice(2);
const hips = variant === '--check-hips';
const checking = hips || variant === '--check-bends';
const bending = checking || variant === '--bends';
const arms = variant === '--arm-controls';
assert(process.argv.length === 4 || (process.argv.length === 5 && (variant === '--transitions' || bending || arms)));
const fp = require(path.resolve(modulePath));
const atlas = bending ? fs.readFileSync(path.join(__dirname, '../assets/anatomy.fpsolid')) : null;
fs.mkdirSync(destination);
const digest = bytes => createHash('sha256').update(bytes).digest('hex');
const atlasDigest = atlas && digest(atlas);

// The full sweep is several GiB. Send each real export to the same independent
// reader as --muscles, keeping failures and the deepest folds at age two for
// the damage tests. --bends still writes every GLB for surface studies.
function inspect(glb, report) {
    const checker = path.join(__dirname, 'check_registration.mjs');
    const run = spawnSync(process.execPath, [checker, '--muscles', '-'],
        {input:glb, encoding:'utf8'});
    try {
        assert.ifError(run.error);
        const row = JSON.parse(run.stdout);
        assert.equal(row.sha256, report.sha256);
        assert.equal(row.atlas_sha256, atlasDigest);
        assert.equal(row.subject, report.person.id);
        assert.equal(row.count, 53);
        assert.equal(row.records.filter(r => r.name.split(" ")[0] === "DIAPHRAGM").length, 1);
        assert(row.tested > 0);
        report.registration = row;
        assert.equal(run.status, 0);
        assert.equal(run.stderr, '');
        assert.equal(row.outside+row.ambiguous, 0);
        return true;
    } catch (error) {
        report.failure = {exit:run.status, signal:run.signal, error:error.message, stderr:run.stderr};
        process.exitCode = 1;
        return false;
    }
}

// Authored inputs, not records of children or a growth chart. Hold height
// and mass fixed across the two fits at each age.
const pairs = [[3, 97, 15], [5, 110, 18], [8, 128, 26], [11, 144, 37],
               [14, 161, 52], [17, 170, 63]];
// Fill in the intervening years. Include the youngest supported age,
// half steps where the adult form enters and a few fully grown controls.
// These cases check the moving triangles and carry no survey comparison.
const transitions = [
    [2,87,12], [2.5,92,13.5], [3.5,100.25,15.75], [4,103.5,16.5],
    [6,116,20], [7,122,23], [9,134,30], [10,139,33], [10.5,141.5,35],
    [12,150,42], [13,155,47], [15,164,56], [16,167,59],
    [17.5,170.75,64.125], [18,171.5,65.25], [18.5,172.25,66.375],
    [19,173,67.5], [19.5,173.75,68.625], [20,174.5,69.75], [20.5,175.25,70.875],
    [21,176,72], [28,171,64], [34,180,84], [42,176,72], [60,176,72], [86,176,72], [110,176,72],
];
// The shoulder-to-elbow axis can leave a thin upper arm. On a broad
// trunk, folding the elbow can instead bring the forearm into the ribs.
// Specify metres directly to preserve the request ID at 1.8796 m.
const armControls = [
    [28,1.71,60,'lean'],
    [28,1.8796,55,'tall'],
    [28,1.8796,55,'tall-18',{body_fat_percent:18}],
    [36,1.6,95,'short-95'],
    [36,1.6,100,'short'],
    [36,1.6,100,'short-38',{body_fat_percent:38}],
    [29,1.88,107,'muscular',{body_fat_percent:9, muscularity:1}],
];
// Hold the opposite knee at the first knot. Approach the intermediate
// knot from both sides and check the last hundredth of a degree. An
// intrusion between the thigh and calf can hide in the silhouette.
function flexion() {
    const standing = require('../crates/franken-people/tests/deep-squat.json').keys[0].pose.angles_deg;
    const trials = {};
    for (const angle of [112, 114, 115.99, 116, 116.01, 120, 125, 129, 129.99, 130]) {
        for (const [left, right] of [[angle, 60], [60, angle]]) {
            const angles_deg = {...standing, 'left.knee':left, 'right.knee':right};
            trials[`bend-${left}-${right}`] = JSON.stringify({angles_deg});
        }
    }
    return trials;
}
// A straight hip isolates the knee fold. Seated and deep bends also
// challenge the front of the thigh where it meets the lower abdomen.
function hipFlexion() {
    const clip = require('../crates/franken-people/tests/deep-squat.json');
    const deep = clip.keys.find(key => key.time_s === 1.25).pose;
    for (const side of ['left', 'right']) {
        assert.equal(deep.angles_deg[side+'.hip'], 111);
        assert.equal(deep.angles_deg[side+'.knee'], 116);
    }
    return {seated:'seated', squat:'squat', deep:JSON.stringify(deep)};
}
const poses = hips ? hipFlexion() : bending ? flexion() : {
    stand: 'stand',
    raised: 't-pose',
    // Upper arms down, forearms forward for the shoulder calipers.
    calipers: JSON.stringify({angles_deg: {'left.elbow': 90, 'right.elbow': 90}}),
};
const sizes = bending ? [...pairs, ...transitions].filter(([age]) => age <= 8).sort((a,b) => a[0]-b[0])
                      : arms ? armControls : variant ? transitions : pairs;
for (const [age, size, kg, label=age, controls] of sizes) {
    for (const sex of ['female', 'male']) {
        const name = variant ? sex : (sex==='female'?'girl':'boy');
        const height_m = arms ? size : size/100;
        const input = variant ? JSON.stringify({age_years:age, sex, height_m, mass_kg:kg, ...controls})
                              : `${age}y ${name} ${size}cm ${kg}kg`;
        let model;
        try {
            model = new fp.Model(input);
        } catch (error) {
            if (!arms) throw error;
            const failure = JSON.parse(String(error));
            assert.equal(failure.ok, false);
            assert.equal(failure.error.code, 'infeasible');
            const file = `${name}-${label}.error.json`;
            const report = JSON.stringify({file, input, error:failure.error});
            fs.writeFileSync(path.join(destination, file), report+'\n', {flag:'wx'});
            console.log(report);
            process.exitCode = 1;
            continue;
        }
        try {
            const {person, fit} = JSON.parse(model.inspect());
            assert.equal(person.request.age_years, age);
            assert.equal(person.request.sex, sex);
            assert.equal(person.request.mass_kg, kg);
            assert.equal(person.request.height_m, height_m);
            assert(Math.abs(fit.height_m-height_m)<1e-10);
            assert(Math.abs(fit.mass_proxy_kg-kg)<1e-6);
            for (const [study, pose] of Object.entries(poses)) {
                const file = `${name}-${label}-${study}.glb`;
                const glb = bending
                    ? model.anatomy(atlas, JSON.stringify({overlay:true, layers:['muscle'], pose}))
                    : model.pose(pose);
                const report = {input, person, fit, study, pose, file, sha256: digest(glb)};
                if (checking) {
                    const passed = inspect(glb, report);
                    report.retained = !passed || (age===2 && (study==='deep' || study.split('-').includes('130')));
                }
                if (report.retained!==false)
                    fs.writeFileSync(path.join(destination, file), glb, {flag: 'wx'});
                fs.writeFileSync(path.join(destination, file+'.json'), JSON.stringify(report)+'\n', {flag: 'wx'});
                console.log(JSON.stringify(report));
            }
        } finally {
            model.free();
        }
    }
}
