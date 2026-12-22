// Export paired synthetic growth studies for check_juvenile.py.
// node scripts/juvenile.cjs out/js/fp_wasm.js out/growth
'use strict';

const assert = require('node:assert/strict');
const {createHash} = require('node:crypto');
const fs = require('node:fs');
const path = require('node:path');

const [modulePath, destination] = process.argv.slice(2);
assert.equal(process.argv.length, 4);
const fp = require(path.resolve(modulePath));
fs.mkdirSync(destination);
const digest = bytes => createHash('sha256').update(bytes).digest('hex');

// Authored inputs, not records of children or a growth chart. Hold height
// and mass fixed across the two fits at each age.
const pairs = [[3, 97, 15], [5, 110, 18], [8, 128, 26], [11, 144, 37],
               [14, 161, 52], [17, 170, 63]];
const poses = {
    stand: 'stand',
    raised: 't-pose',
    // Upper arms down, forearms forward for the shoulder calipers.
    calipers: JSON.stringify({angles_deg: {'left.elbow': 90, 'right.elbow': 90}}),
};
for (const [age, cm, kg] of pairs) {
    for (const sex of ['girl', 'boy']) {
        const input = `${age}y ${sex} ${cm}cm ${kg}kg`;
        const model = new fp.Model(input);
        try {
            const {person, fit} = JSON.parse(model.inspect());
            assert.equal(person.request.age_years, age);
            assert.equal(person.request.sex, sex === 'girl' ? 'female' : 'male');
            assert.equal(person.request.mass_kg, kg);
            assert.equal(person.request.height_m, cm / 100);
            for (const [study, pose] of Object.entries(poses)) {
                const file = `${sex}-${age}-${study}.glb`;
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
