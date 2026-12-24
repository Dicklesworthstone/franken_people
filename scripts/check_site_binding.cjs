#!/usr/bin/env node
// Replay the CLI study through the public Node binding. Keep the acquisition,
// saved point and inverse separate. Only a saved point must retain every bit.
// node scripts/check_site_binding.cjs out/js/fp_wasm.js out/sites out/sites-node
'use strict';
const assert = require('node:assert/strict');
const {createHash} = require('node:crypto');
const fs = require('node:fs');
const path = require('node:path');

assert.equal(process.argv.length, 5, 'supply the Node module, CLI study and a new output directory');
const [modulePath, source, out] = process.argv.slice(2).map(x => path.resolve(x));
const wasm = path.join(path.dirname(modulePath), path.basename(modulePath, '.js')+'_bg.wasm');
const hash = bytes => createHash('sha256').update(bytes).digest('hex');
const digest = file => hash(fs.readFileSync(file));
const stringify = JSON.stringify;
const record = JSON.parse(fs.readFileSync(path.join(source, 'report.json')));
assert.equal(record.schema, 'frankenpeople.site-study/1');
assert.equal(record.exit_status, 0);
const api = require(modulePath);
const targets = ['full_weights', 'four_weights', 'collider', 'person', 'light', 'medium', 'clothing'];
const start = performance.now();
const report = {
    schema: 'frankenpeople.site-binding/1', argv: process.argv, node: process.version,
    inputs: Object.fromEntries([modulePath, wasm, __filename, path.join(source, 'report.json')]
        .map(file => [file, digest(file)])),
    controls: [], captures: [], levels: {}, files: {}, exit_status: 1,
    units: 'metres, seconds, radians, newtons, watts', absolute_error_limit: 1e-9,
};
fs.mkdirSync(out);
function keep(name, object) {
    const data = stringify(object)+'\n';
    fs.writeFileSync(path.join(out, name), data, {flag:'wx', mode:0o600});
    report.files[name] = hash(data);
}
function input(name) {
    const data = fs.readFileSync(path.join(source, name));
    assert.equal(hash(data), record.files[name], 'changed '+name);
    return data.toString('utf8');
}
const original = name => JSON.parse(input(name+'.log')).data;
function reject(label, code, call) {
    assert.throws(call, e => {
        const {ok, error} = JSON.parse(String(e));
        assert.equal(ok, false);
        assert.equal(error.code, code);
        report.controls.push({label, error});
        return true;
    });
}
function compare(a, b, key, result) {
    if (typeof a === 'number') {
        assert(Number.isFinite(a) && Number.isFinite(b), key);
        const difference = Math.abs(a-b);
        assert(difference <= report.absolute_error_limit, key+' error '+difference);
        if (difference > result.max_error) Object.assign(result, {max_error:difference, worst:key});
    } else if (a && typeof a === 'object') {
        assert.equal(Array.isArray(a), Array.isArray(b), key);
        assert.deepEqual(Object.keys(a).sort(), Object.keys(b).sort(), key);
        for (const k of Object.keys(a)) {
            // These hash the exact frame on each runtime. Check the chain
            // within the take. A different libm can change their last bits.
            if (k !== 'pose_sha256') compare(a[k], b[k], key+'.'+k, result);
        }
    } else assert.equal(a,b,key);
}

function run(model, subject) {
    report.phase = 'acquisition';
    const clip = input('motion.json');
    const opening = JSON.parse(input('stand.json')).pose;
    assert.deepEqual(opening, JSON.parse(clip).keys[0].pose);
    const capture = JSON.parse(model.sites(stringify(opening), input('acquire.json')));
    keep('acquired.json', capture);
    const initial = original('acquired');
    assert.equal(capture.sites.length, initial.sites.length);
    for (const [i, row] of capture.sites.entries()) {
        const a = row.capture, b = initial.sites[i].capture;
        assert.equal(row.name, initial.sites[i].name);
        assert.equal(a.pose_sha256, row.trace.samples[0].pose_sha256);
        assert.deepEqual(row.trace.site, a.site);
        assert.deepEqual(a.site.surface, b.site.surface);
        assert.deepEqual(a.site.vertices, b.site.vertices);
        assert.equal(a.site.triangle, b.site.triangle);
        assert.equal(a.site.uncertainty_m, b.site.uncertainty_m);
        const delta = Math.hypot(...a.closest_m.map((x,j)=>x-b.closest_m[j]));
        report.captures.push({name:row.name, distance_m:delta, same_id:a.site.id===b.site.id});
        assert(delta <= report.absolute_error_limit,
               row.name+' acquisition differs by '+delta+' m (limit '+report.absolute_error_limit+' m)');
    }
    const replay = request => JSON.parse(model.animate_sites(clip, 1, 4, stringify(request)));
    report.phase = 'replay';
    for (const target of targets) {
        report.current = target;
        const expected = original('follow-'+target);
        const request = JSON.parse(input(target+'-requests.json'));
        const web = replay(request);
        keep(target+'.json', web);
        const result = {max_error:0, mapped:0, unsupported:0};
        const poses = web.sites[0].trace.samples.map(s => s.pose_sha256);
        assert.equal(poses.length, record.times_s.length);
        if (report.pose_sha256 === undefined) report.pose_sha256 = poses;
        assert.deepEqual(poses, report.pose_sha256);
        assert(poses.every(s => /^[0-9a-f]{64}$/.test(s)));
        const inverse = {target, sites:[]}, corresponding = [];
        for (const [i, row] of web.sites.entries()) {
            const native = expected.sites[i], {site, mapping, samples} = row.trace;
            assert.equal(row.name, native.name);
            assert.deepEqual(site, native.trace.site, 'changed saved site '+row.name);
            assert.deepEqual(mapping, native.trace.mapping, 'changed '+target+' map at '+row.name);
            assert.deepEqual(samples.map(s=>s.pose_sha256), poses);
            for (const load of row.loads) {
                const sample = samples.find(s=>s.time_s === load.time_s);
                assert.equal(load.pose_sha256, sample.pose_sha256);
                assert.deepEqual(load.site, site);
            }
            const back = {...request.sites[i], address:{kind:'inverse',mapping:native.trace.mapping}};
            if (mapping.coverage === 'mapped') {
                inverse.sites.push(back);
                corresponding.push(row);
                result.mapped++;
            } else {
                assert.equal(mapping.coverage,'unsupported');
                result.unsupported++;
                if (result.unsupported === 1)
                    reject(target+' absent inverse','invalid_site',()=>replay({target, sites:[back]}));
            }
        }
        compare(web, expected, target, result);
        if (inverse.sites.length) {
            const recovered = replay(inverse);
            keep(target+'-inverse.json', recovered);
            assert.deepEqual(recovered.sites, corresponding);
        }
        report.levels[target] = result;
        delete report.current;
        console.log(target, result);
    }
    report.phase = 'negative controls';
    const saved = input('full_weights-requests.json');
    const wrong = new api.Model(stringify({...subject, height_m:subject.height_m+0.03}));
    try {
        reject('refit before load', 'site_mismatch', ()=>wrong.animate_sites(clip,1,4,saved));
    } finally { wrong.free(); }
    const side = JSON.parse(saved);
    side.sites[0].address.site.side = 'right';
    reject('swapped side', 'invalid_site', ()=>replay(side));
    const owner = original('follow-person').sites[0].trace.mapping;
    const back = mapping => replay({target:'person', sites:[{name:'tip',address:{kind:'inverse',mapping}}]});
    reject('other draw', 'invalid_site', ()=>back({...owner, mesh:'body'}));
    reject('other map', 'invalid_site', ()=>back({...owner, map_sha256:'0'.repeat(64)}));
}

try {
    report.phase = 'setup';
    assert.equal(JSON.parse(api.capabilities()).sites,'frankenpeople.sites/1');
    const subject = original('export-full_weights').person.request;
    const model = new api.Model(stringify(subject));
    try { run(model, subject); } finally { model.free(); }
    report.phase = 'input integrity';
    for (const [file, before] of Object.entries(report.inputs)) assert.equal(digest(file), before);
    delete report.phase;
    report.exit_status = 0;
} catch (e) {
    report.first_failure = String(e);
    console.error(e);
    process.exitCode = 1;
} finally {
    report.elapsed_s = (performance.now()-start)/1000;
    report.verified = Object.keys(report.levels).length;
    report.failed = Number(report.current !== undefined);
    report.unverified = targets.length-report.verified-report.failed;
    keep('report.json', report);
}
