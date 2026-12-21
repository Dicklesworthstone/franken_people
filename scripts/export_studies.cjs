// Export discrete jaw and knee studies on exactly the fits used by check_forms.py,
// plus the two synthetic younger subjects. Keep every GLB for independent checks.
// node scripts/export_studies.cjs MODULE REQUESTS NEW_DIRECTORY
'use strict';
const fs = require('node:fs');
const path = require('node:path');
const assert = require('node:assert/strict');
const {createHash} = require('node:crypto');

const [modulePath, requests, dir] = process.argv.slice(2);
const fp = require(path.resolve(modulePath));
const atlas = fs.readFileSync(path.join(__dirname, '../assets/anatomy.fpsolid'));
const bones = ['FEMUR', 'FIBULA', 'TIBIA', 'PATELLA'].flatMap(b => [b+'_L', b+'_R']);
const examples = {child:'3.5y girl 37.5lb normal height', boy:'8y boy 128cm 26kg'};

function save(file, bytes, subject, pose) {
    fs.writeFileSync(path.join(dir, file), bytes, {flag:'wx'});
    console.log(JSON.stringify({file, subject, pose, bytes:bytes.length,
        sha256:createHash('sha256').update(bytes).digest('hex')}));
}

fs.mkdirSync(dir);
for (const name of ['adult', 'woman', 'short', 'tall', 'muscular', 'child', 'boy']) {
    const original = examples[name] ? null :
        JSON.parse(fs.readFileSync(path.join(requests, name+'.json')));
    const model = new fp.Model(examples[name] ?? JSON.stringify(original.person.request));
    try {
        const {person, fit} = JSON.parse(model.inspect());
        if (original) {
            assert.equal(person.id, original.person.id);
            assert.equal(fit.model, original.fit.model);
            assert.equal(fit.basis_sha256, original.fit.basis_sha256);
        }
        for (const jaw of [0, 7, 15, 24, 32]) {
            const pose = JSON.stringify({angles_deg:{jaw}});
            save('portrait-'+name+'-'+jaw+'.glb', model.portrait(pose), person.id, pose);
        }
        for (const key of ['stand', 'seated', 'squat', 30, 45, 60, 75, 90, 105, 116, 123, 130]) {
            const pose = typeof key === 'string' ? key : JSON.stringify({angles_deg:{
                'left.knee':key, 'right.knee':key, 'left.abduct':15, 'right.abduct':15
            }});
            const query = JSON.stringify({overlay:true, search:bones, pose});
            save('knee-'+name+'-'+key+'.glb', model.anatomy(atlas, query), person.id, pose);
        }
    } finally {
        model.free();
    }
}
