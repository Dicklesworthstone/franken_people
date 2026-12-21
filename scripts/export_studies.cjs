// Export discrete jaw and knee studies on exactly the fits used by check_forms.py,
// plus the two synthetic younger subjects. Keep every GLB for independent checks.
// node scripts/export_studies.cjs MODULE REQUESTS NEW_DIRECTORY [--thighs|--asymmetric|--squats]
'use strict';
const fs = require('node:fs');
const path = require('node:path');
const assert = require('node:assert/strict');
const {createHash} = require('node:crypto');

const [modulePath, requests, dir, ...options] = process.argv.slice(2);
const thighs = options[0] === '--thighs', asymmetric = options[0] === '--asymmetric';
const squats = options[0] === '--squats';
assert(!options.length || (options.length === 1 && (thighs || asymmetric || squats)),
    'Expected --thighs, --asymmetric or --squats after the output directory');
const fp = require(path.resolve(modulePath));
const atlas = squats ? null : fs.readFileSync(path.join(__dirname, '../assets/anatomy.fpsolid'));
const deep = require('../crates/franken-people/tests/deep-squat.json');
const bottom = JSON.stringify(deep.keys[1].pose);
const bones = ['FEMUR', 'FIBULA', 'TIBIA', 'PATELLA'].flatMap(b => [b+'_L', b+'_R']);
const muscles = ['ADDUCTOR_MAGNUS', 'BICEPS_FEMORIS_LONG_HEAD', 'BICEPS_FEMORIS_SHORT_HEAD']
    .flatMap(m => [m+'_L', m+'_R']);
const examples = {child:'3.5y girl 37.5lb normal height', boy:'8y boy 128cm 26kg'};
const bilateral = ['stand', 'seated', 'squat', 'deep', 30, 45, 60, 75, 90, 105, 116, 123, 130];
// Reverse the same sweep on the opposite side. Bracket each corrective
// onset and sample the deepest bends more closely.
const sweep = [0, 7, 14, 23, 37, 51, 58, 59.99, 60.01, 64, 70, 82, 96, 100, 109, 112,
    114, 115.99, 116.01, 118, 119, 120, 121, 122, 124, 125, 126, 127, 128, 129, 129.99, 130];
const search = asymmetric ? [...bones, ...muscles] : thighs ? muscles : bones;
const prefix = asymmetric ? 'bend-' : thighs ? 'thigh-' : 'knee-';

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
        if (squats) {
            for (const [label, pose, clip] of [
                ['squat', 'squat', 'squat'], ['deep', bottom, JSON.stringify(deep)]
            ]) {
                const stem = name+'-'+label;
                save(stem+'.obj', Buffer.from(model.obj(pose)), person.id, pose);
                save(stem+'.glb', model.pose(pose), person.id, pose);
                save(stem+'-motion.glb', model.animate(clip, 2.5, 24), person.id, clip);
            }
            continue;
        }
        for (const jaw of options.length ? [] : [0, 7, 15, 24, 32]) {
            const pose = JSON.stringify({angles_deg:{jaw}});
            save('portrait-'+name+'-'+jaw+'.glb', model.portrait(pose), person.id, pose);
        }
        for (const [i,key] of (asymmetric ? sweep : bilateral).entries()) {
            const pose = key === 'deep' ? bottom : typeof key === 'string' ? key : JSON.stringify({angles_deg:{
                'left.abduct':15, 'right.abduct':15,
                'left.knee':key, 'right.knee':asymmetric ? sweep.at(-1-i) : key
            }});
            const query = JSON.stringify({overlay:true, search, pose});
            save(prefix+name+'-'+key+'.glb', model.anatomy(atlas, query), person.id, pose);
        }
    } finally {
        model.free();
    }
}
