#!/usr/bin/env node
// Independent synthetic inputs for the public CLI, the generated Node bindings and a fresh store.
// node scripts/check_identity.cjs /path/to/people /path/to/fp_wasm.js out/new-study/people.db
'use strict';
const assert = require('node:assert/strict');
const {spawnSync} = require('node:child_process');
const {createHash} = require('node:crypto');
const fs = require('node:fs');
const path = require('node:path');

const args = process.argv.slice(2);
assert.equal(args.length, 3, 'supply the people binary, trusted Node bindings and a fresh database path');
const [exe, js, db] = args.map(p => path.resolve(p));
const dir = path.dirname(db);
const api = require(js);
const json = JSON.stringify;
const sha = b => createHash('sha256').update(b).digest('hex');
const bytes = p => fs.readFileSync(p);
const hash = p => sha(bytes(p));
const write = (p, value) => fs.writeFileSync(p, value, {flag: 'wx', mode: 0o600});
const database = () => fs.existsSync(db) ? hash(db) : null;
const sibling = name => path.join(dir, name);
const root = path.resolve(__dirname, '..');
assert(!fs.existsSync(db), 'the database must be new');
fs.mkdirSync(dir, {recursive: true});
const evidence = fs.mkdtempSync(sibling('identity-'));
const file = name => path.join(evidence, name);
const start = performance.now();
const elapsed = () => Math.round(performance.now() - start);
const results = [], calls = [], ids = new Map();
const report = {schema: 'frankenpeople.identity-check/1', command: process.argv,
  units: {length:'m', mass:'kg', age:'years', time:'ms'}, cases: results, calls};
const build = () => ({
  program: hash(exe), bindings: hash(js), wasm: hash(js.replace(/\.js$/, '_bg.wasm')),
  driver: hash(__filename), body: hash(path.join(root, 'assets/body.fpsolid')),
});
const tick = (host, code, exit, ms, input) => {
  calls.push({host, code, exit, ms:elapsed()-ms, input:input === undefined ? null : sha(input)});
};
function cli(command, argv, input, expected=0) {
  const at = elapsed();
  const p = spawnSync(exe, [command, ...argv, '--json'], {cwd: evidence, input, timeout:240000,
    maxBuffer: 4*1024*1024, shell:false});
  if (p.error) throw p.error;
  const message = JSON.parse((p.stdout.length ? p.stdout : p.stderr).toString('utf8'));
  tick(command, message.error?.code, p.status, at, input);
  assert.equal(p.status, expected, command+' exit');
  assert.equal(message.ok, !expected, command+' ok');
  return expected ? message.error : message.data;
}
function binding(text, negative=false) {
  const at = elapsed();
  let m, error, data;
  try {
    m = new api.Model(text);
    data = JSON.parse(m.inspect());
  } catch (e) {
    error = JSON.parse(String(e)).error;
  } finally { m?.free(); }
  tick('wasm', error?.code, error ? 1 : 0, at, text);
  assert.equal(!!error, negative, 'Wasm verdict');
  return negative ? error : data;
}

// These reference keys were recorded independently of the process under test.
const known = {
  girl: 'fp1_73a469ac9fbbeb5a556e178a2a5f6b28eefe409aa2a53a8ff39d1c0815f8f772',
  supplied: 'fp1_266bef46b5001a610911f8ec6f8e0b5fc8dc436db7af598660534a765e56289e',
  customary: 'fp1_76e3771db4169f696f80801dfa5a6330a0072af0942203cd4558eb3b9d004984',
  zero: 'fp1_3d394917646f55a0f9e28aafab33241d03fb3921b938ff177cf491dabdb07f5a',
  fractional: 'fp1_b3e858a0d8f536cea843b2219a9e0fd33b37f851b1224e44b15309d14cf64a75',
};
const fields = ['shoulders','chest','torso','waist','hips','arms','thigh','calf','neck'];
const zeros = Object.fromEntries(fields.map(k => [k, 0]));
const girl = {sex:'female', age_years:3.5, mass_kg:17.009713875};
const man = {sex:'male', age_years:32, height_m:1.78, mass_kg:74};
const infant = {sex:'female', age_years:2.00000000046, mass_kg:14};
const describe = (request, height_m = request.height_m) => ({
  request: {height_m:null, legs:'average', body_fat_percent:null, muscularity:null, build:zeros, ...request},
  height_m, height_source:request.height_m === undefined ? 'who_median24_to60_months' : 'supplied',
});
// Interpolate the first two reference entries in millionths of a metre.
// Time and output are integers in ten-billionths of their respective units.
function firstMonth(t) {
  const unit = 10000000000n;
  const a = 857153n, b = 865904n; // millionths of a metre
  const n = a * unit + (b - a) * 12n * (t - 2n * unit);
  return Number((n + 500000n) / 1000000n) / 1e10;
}
function envelope(data) { return {schema:'frankenpeople.cli/1', ok:true, data}; }
function checkID(group, expected, v) {
  const p = v.person ?? v;
  assert.match(p.id, /^fp1_[0-9a-f]{64}$/);
  for (const field of ['request','height_m','height_source']) {
    assert.deepEqual(p[field], expected[field], field);
  }
  if (known[group]) assert.equal(p.id, known[group], 'stable ID');
  if (!ids.has(group)) {
    assert(![...ids.values()].includes(p.id), 'two distinct requests have the same ID');
    ids.set(group, p.id);
  }
  assert.equal(p.id, ids.get(group), 'different IDs for equivalent requests');
  if (v.fit) {
    assert.equal(v.fit.basis_sha256, report.digests.body);
    assert.equal(v.fit.model, report.model);
  }
  return p.id;
}
function test(label, raw, verify) {
  const name = label+'.json';
  const input = Buffer.from(raw, 'utf8');
  write(file(name), input);
  const at = elapsed();
  const entry = {label, file:name, bytes:input.length, digest:sha(input), from:calls.length,
    before:database(), ok:false};
  results.push(entry);
  try {
    verify(input, entry);
    entry.ok = true;
  } finally {
    Object.assign(entry, {ms:elapsed()-at, to:calls.length, after:database()});
    console.log(json({label, ok:entry.ok, ms:entry.ms, calls:entry.to-entry.from, code:entry.code}));
  }
}
const source = ['--input','-'];
const store = ['--db',db];
const count = () => cli('list', store).ids;
function accept(label, group, expected, raw, sentence) {
  test(label, raw, (input, entry) => {
    entry.group = group;
    const disk = ['--input',file(entry.file)];
    const stdin = cli('parse', source, input);
    const id = entry.id = checkID(group, expected, stdin);
    for (const v of [cli('parse',disk), cli('inspect',source,input), binding(input.toString())])
      checkID(group, expected, v);
    if (sentence) {
      entry.description = sentence;
      checkID(group, expected, cli('parse',[sentence]));
      checkID(group, expected, binding(sentence));
    }
    // Each host must also be able to consume the previous normalized result.
    let replay = json(envelope(stdin));
    for (let i=0;i<2;i++) {
      const value = i === 0 ? binding(replay) : cli('parse',source,replay);
      checkID(group, expected, value);
      replay = json(envelope(value));
    }
    if (group === 'girl') {
      const saved = cli('save',[...disk,...store]);
      assert.equal(saved.id, id);
      assert.equal(saved.created, !entry.before);
      const loaded = cli('load',[...store,'--id',id]);
      checkID(group, expected, loaded);
      checkID(group, expected, binding(json(envelope(loaded))));
      const prior = database();
      assert.equal(cli('save',[...source,...store],json(envelope(loaded))).created, false);
      assert.equal(database(), prior, 'idempotent save changed the store');
      assert.deepEqual(count(), [id]);
    }
    if (entry.before) assert.equal(database(),entry.before);
  });
}
function refuse(label, raw, code, field) {
  test(label, raw, (input, entry) => {
    Object.assign(entry, {code, field});
    const disk = ['--input',file(entry.file)];
    const glb = file(label+'.glb');
    for (const error of [cli('parse',disk,undefined,2), cli('inspect',source,input,2),
      binding(input.toString(),true), cli('save',[...source,...store],input,2),
      cli('create',[...disk,'-o',glb],undefined,2)]) {
      assert.equal(error.code, code, 'refusal class');
      assert(error.hint?.length, 'missing repair hint');
      if (field) assert(error.message.includes(field), 'missing path '+field);
    }
    assert(!fs.existsSync(glb), 'rejected request created an output');
    assert.equal(database(),entry.before, 'rejected request changed the store');
  });
}

function stale() {
  // Change a single digit in a private copy of the synthetic record without asking a reader
  // or a second database engine to interpret it. The authentic store stays untouched.
  const altered = bytes(db), marker = Buffer.from('"mass_kg":17.009713875');
  const copy = file('altered.db');
  let n=0;
  for (let i = altered.indexOf(marker); i !== -1; i = altered.indexOf(marker, i+marker.length)) {
    altered[i + marker.indexOf('7.')] = 54; // 16.009713875 kg, same length
    n++;
  }
  assert(n>0, 'no stored mass found');
  write(copy, altered);
  test('stale-row',json(girl),(input, entry) => {
    entry.altered = sha(altered);
    for (const error of [cli('load',['--db',copy,'--id',known.girl],undefined,4),
      cli('save',[...source,'--db',copy],input,4)]) {
      assert.equal(error.code, 'corrupt_record');
    }
    assert.equal(hash(copy),entry.altered);
    assert.equal(database(),entry.before);
  });
}

const plan = [];
function corpus() {
  const good = (...args) => plan.push(() => accept(...args));
  const bad = (...args) => plan.push(() => refuse(...args));
  good('42-months','girl',describe(girl,.990448),json(girl),'3.5 year old girl weighing 37.5 pounds and normal height');
  const explicit = {...girl, height_m:.990448};
  good('explicit','supplied',describe(explicit),json(explicit));
  const adult = {...man, age_years:34, height_m:1.8034, mass_kg:83.91458845, legs:'long', body_fat_percent:12};
  good('customary','customary',describe(adult),json(adult),"34 year old male, height 5'11, weight 185 pounds, 12% body fat, long legs");
  const pin = {model:report.model, basis_sha256:report.digests.body};
  const doc = {request:girl, id:known.girl, person:{request:girl, id:known.girl}, fit:pin};
  good('equivalent','girl',describe(girl,.990448),
    ' \r\n'+json(envelope({...doc, request:{mass_kg:girl.mass_kg, age_years:3.5, sex:'female'},
      pose:{angles_deg:{jaw:4}}, clothing:{external:'synthetic café'}}))+'\n');
  const exact = json(envelope({...doc, note:'café'}));
  const edge = exact+' '.repeat(1024*1024-Buffer.byteLength(exact));
  good('one-mib','girl',describe(girl,.990448),edge);
  bad('over-one-mib',edge+' ','too_large');
  bad('depth','{"request":'+'['.repeat(150)+'0'+']'.repeat(150)+'}','invalid_json');
  const base = json(man);
  bad('repeated',base.replace('74','74,"mass_kg":75'),'invalid_json','/mass_kg');
  bad('escaped',json(envelope(doc)).replace('"sex":','"s\\u0065x":"female","sex":'),
    'invalid_json','/data/request/sex');
  bad('nested-member',json(envelope(doc)).replace('"fit":','"\\u0066it":null,"fit":'),
    'invalid_json','/data/fit');
  bad('changed-mass',json(envelope({...doc,person:{request:{...girl,mass_kg:18}}})),
    'identity_mismatch','/data/person/request');
  bad('conflict',json(envelope({...doc,id:known.zero})),'identity_mismatch','/data/id');
  bad('wrong-id-type',json(envelope({...doc,person:{...doc.person,id:12}})),'identity_mismatch','/data/person/id');
  for (const key of Object.keys(pin)) {
    for (const [kind, wrong] of Object.entries({number:32, absentValue:null, stale:'previous'})) {
      bad(key+'-'+kind,json(envelope({...doc,fit:{...pin,[key]:wrong}})),'model_mismatch','/data/fit/'+key);
    }
  }
  bad('nested-pin',json(envelope({...doc,person:{...doc.person,report:{model:null}}})),
    'model_mismatch','/data/person/report/model');
  bad('top-pin',json({...envelope(doc),basis_sha256:0}),'model_mismatch','/basis_sha256');
  const normalized = {...infant,age_years:2.0000000005};
  const height = firstMonth(20000000005n);
  assert.equal(height,.8571530001);
  good('fractional','fractional',describe(normalized,height),json(infant));
  good('normalized','fractional',describe(normalized,height),json(normalized));
  good('second-birthday','young',describe({...infant,age_years:2},firstMonth(20000000000n)),
    json({...infant,age_years:2}));
  good('oldest','oldest',describe({...man,age_years:110}),json({...man,age_years:110}));
  bad('too-young',json({...infant, age_years:1.9999999999999998}),'out_of_range');
  bad('too-old',json({...man, age_years:110.00000000000001}),'out_of_range');
  bad('needs-height',json({...infant,age_years:5.00000000001}),'height_required');
  good('zero','zero',describe(man),base);
  const face = {...man,face:14};
  good('face','face',describe(face),json(face));
  for (const key of fields) {
    const signed = base.slice(0,-1)+',"build":{"'+key+'":-0.0}}';
    good(key+'-zero','zero',describe(man),signed);
    const varied = {...man,build:{...zeros,[key]:1e-13}};
    good(key+'-little',key,describe(varied),signed.replace('-0.0','1e-13'));
  }
  plan.push(stale);
}
try {
  for (const p of [exe,js]) assert(fs.statSync(p).isFile());
  report.digests = build();
  const text = fs.readFileSync(path.join(root,'crates/franken-people/src/body.rs'),'utf8');
  report.model = text.match(/const MODEL_VERSION: &str = "([^"]+)";/)[1];
  report.version = cli('version',[]);
  corpus();
  for (const run of plan) run();
  assert.deepEqual(build(),report.digests,'binary, assets or driver changed during study');
  assert.deepEqual(count(),[known.girl]);
  report.rows = 1;
  report.groups = Object.fromEntries(ids);
  report.ok = true;
} catch (e) {
  report.ok = false;
  report.error = e.message.split('\n')[0].slice(0,220);
  console.error(e);
  process.exitCode = 1;
} finally {
  const failed = results.filter(r=>!r.ok);
  report.firstFailed = failed[0]?.label ?? (report.ok ? null : 'setup or final comparison');
  report.counts = {planned:plan.length, checked:results.length, failed:failed.length,
    skipped:plan.length-results.length, unknown:calls.filter(c=>c.exit == null).length};
  report.ms = elapsed();
  write(file('report.json'),JSON.stringify(report,null,2)+'\n');
  console.log(json({evidence, ok:report.ok, ms:report.ms, ...report.counts}));
}
