// Export discrete jaw, knee, hip and arm studies. Keep every GLB for independent checks.
// node scripts/export_studies.cjs MODULE REQUESTS NEW_DIRECTORY [--thighs|--asymmetric|--squats|--pelvis|--muscles|--calves|--arms]
'use strict';
const fs = require('node:fs');
const path = require('node:path');
const assert = require('node:assert/strict');
const {createHash} = require('node:crypto');

const [modulePath, requests, dir, ...options] = process.argv.slice(2);
const thighs = options[0] === '--thighs', asymmetric = options[0] === '--asymmetric';
const squats = options[0] === '--squats', pelvis = options[0] === '--pelvis';
const calves = options[0] === '--calves', arms = options[0] === '--arms';
const allMuscles = options[0] === '--muscles' || calves;
assert(!options.length || (options.length === 1 && (thighs || asymmetric || squats || pelvis || allMuscles || arms)),
    'Expected --thighs, --asymmetric, --squats, --pelvis, --muscles, --calves or --arms after the output directory');
const fp = require(path.resolve(modulePath));
const atlas = squats ? null : fs.readFileSync(path.join(__dirname, '../assets/anatomy.fpsolid'));
const deep = require('../crates/franken-people/tests/deep-squat.json');
const bottom = JSON.stringify(deep.keys[1].pose);
const bones = ['FEMUR', 'FIBULA', 'TIBIA', 'PATELLA'].flatMap(b => [b+'_L', b+'_R']);
const muscles = ['ADDUCTOR_MAGNUS', 'BICEPS_FEMORIS_LONG_HEAD', 'BICEPS_FEMORIS_SHORT_HEAD']
    .flatMap(m => [m+'_L', m+'_R']);
const examples = {child:'3.5y girl 37.5lb normal height', boy:'8y boy 128cm 26kg'};
// Match the additional synthetic fits in the native hip tests.
if (pelvis || allMuscles || arms) Object.assign(examples, {
    average:'28y man 178cm 78kg', heavy:'40y man 178cm 130kg', lean:'25y woman 175cm 48kg'
});
const ring = ['HIP_BONE', 'ACETABULAR_CARTILAGE', 'ACETABULAR_LABRUM', 'SACROILIAC_CARTILAGE']
    .flatMap(id => [id+'_L', id+'_R']).concat('PUBIC_SYMPHYSIS');
const limbs = ['SHOULDER', 'UPPER_ARM', 'FOREARM', 'WRIST', 'HAND'];
// Each forearm turns the other way, so one file tests both ends of the range.
const flex = (left, right) => JSON.stringify({angles_deg:Object.fromEntries(
    [['left', left], ['right', right]].flatMap(([side, set]) =>
        Object.entries({abduct:15, ...set}).map(([key, deg]) => [side+'.'+key, deg])))});
const fist = {thumb:40, index:90, middle:90, ring:90, little:90};
const uses = {
    stand:'stand', seated:'seated', reach:'reach', 'a-pose':'a-pose', violin:'violin',
    turned:flex({pronate:-75}, {pronate:80}),
    bent:flex({elbow:90, pronate:-75}, {elbow:90, pronate:80}),
    wrist:flex({wrist:45}, {wrist:-45}),
    fist:flex(fist, {...fist, pronate:40})
};
const postures = ['fitted_bind', 'stand', 'seated', 'squat', 'deep', 'reach', 'drive',
    'a-pose', 't-pose', 'piano', 'plie', 'violin'];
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
const subjects = new Set();
for (const name of ['adult', 'woman', 'short', 'tall', 'muscular', ...Object.keys(examples)]) {
    const original = examples[name] ? null :
        JSON.parse(fs.readFileSync(path.join(requests, name+'.json')));
    const model = new fp.Model(examples[name] ?? JSON.stringify(original.person.request));
    try {
        const {person, fit} = JSON.parse(model.inspect());
        assert(!subjects.has(person.id), 'Duplicate fit: '+name);
        subjects.add(person.id);
        if (original) {
            assert.equal(person.id, original.person.id);
            assert.equal(fit.model, original.fit.model);
            assert.equal(fit.basis_sha256, original.fit.basis_sha256);
        }
        if (calves) {
            // Keep the opposite knee on the first knot. Include every muscle,
            // since moving the calf can expose the thigh across the crease.
            const standing = deep.keys[0].pose.angles_deg;
            for (const angle of [116, 116.01, 118, 120, 123, 125, 127, 129, 129.99, 130]) {
                for (const [left, right] of [[angle, 60], [60, angle]]) {
                    const pose = JSON.stringify({angles_deg:{...standing,
                        'left.knee':left, 'right.knee':right}});
                    const query = JSON.stringify({overlay:true, layers:['muscle'], pose});
                    save(`calf-${name}-${left}-${right}.glb`, model.anatomy(atlas, query), person.id, pose);
                }
            }
            continue;
        }
        if (pelvis || allMuscles) {
            const study = pelvis ? 'pelvis' : 'muscles';
            const selection = pelvis ? {search:ring} : {layers:['muscle']};
            for (const key of pelvis ? postures : ['stand', 'seated', 'squat', 'deep', 'reach']) {
                const pose = key === 'deep' ? bottom : key;
                const query = JSON.stringify({overlay:true, ...selection, pose});
                save(study+'-'+name+'-'+key+'.glb', model.anatomy(atlas, query), person.id, pose);
            }
            continue;
        }
        if (arms) {
            const [left,right] = fit.elbow_limits;
            assert.deepEqual([left.side,right.side],['left','right']);
            const closed = flex({elbow:left.max_deg, pronate:-40}, {elbow:120, pronate:40});
            for (const [key, pose] of Object.entries({...uses,closed})) {
                const query = JSON.stringify({overlay:true, layers:['bone'], search:limbs, pose});
                save(`arm-${name}-${key}.glb`, model.anatomy(atlas, query), person.id, pose);
            }
            continue;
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
