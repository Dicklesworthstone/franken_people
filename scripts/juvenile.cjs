// Export paired synthetic growth studies for check_juvenile.py.
// node scripts/juvenile.cjs out/js/fp_wasm.js out/growth
// node scripts/juvenile.cjs out/js/fp_wasm.js out/transitions --transitions
'use strict';

const assert = require('node:assert/strict');
const {createHash} = require('node:crypto');
const fs = require('node:fs');
const path = require('node:path');

const [modulePath, destination, variant] = process.argv.slice(2);
assert(process.argv.length===4 || (process.argv.length===5 && variant==='--transitions'));
const fp = require(path.resolve(modulePath));
fs.mkdirSync(destination);
const digest = bytes => createHash('sha256').update(bytes).digest('hex');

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
const poses = {
    stand: 'stand',
    raised: 't-pose',
    // Upper arms down, forearms forward for the shoulder calipers.
    calipers: JSON.stringify({angles_deg: {'left.elbow': 90, 'right.elbow': 90}}),
};
for (const [age, cm, kg] of variant ? transitions : pairs) {
    for (const sex of ['female', 'male']) {
        const name = variant ? sex : (sex==='female'?'girl':'boy');
        const input = variant ? JSON.stringify({age_years:age, sex, height_m:cm/100, mass_kg:kg})
                              : `${age}y ${name} ${cm}cm ${kg}kg`;
        const model = new fp.Model(input);
        try {
            const {person, fit} = JSON.parse(model.inspect());
            assert.equal(person.request.age_years, age);
            assert.equal(person.request.sex, sex);
            assert.equal(person.request.mass_kg, kg);
            assert.equal(person.request.height_m, cm / 100);
            assert(Math.abs(fit.height_m-cm/100)<1e-10);
            assert(Math.abs(fit.mass_proxy_kg-kg)<1e-6);
            for (const [study, pose] of Object.entries(poses)) {
                const file = `${name}-${age}-${study}.glb`;
                const glb = model.pose(pose);
                const report = {input, person, fit, study, pose, file, sha256: digest(glb)};
                fs.writeFileSync(path.join(destination, file), glb, {flag: 'wx'});
                fs.writeFileSync(path.join(destination, file+'.json'), JSON.stringify(report)+'\n', {flag: 'wx'});
                console.log(JSON.stringify(report));
            }
        } finally {
            model.free();
        }
    }
}
