// Exercise the published checker on one passing muscle export and damaged copies.
// node scripts/test_registration.mjs MUSCLE_GLB NEW_DIRECTORY
import assert from "node:assert/strict";
import {spawnSync} from "node:child_process";
import {mkdirSync, readFileSync, writeFileSync} from "node:fs";
import {join} from "node:path";
import {fileURLToPath} from "node:url";

const [source,directory]=process.argv.slice(2);
const raw=readFileSync(source), size=raw.readUInt32LE(12);
const original=JSON.parse(raw.subarray(20,20+size));
const checker=fileURLToPath(new URL("./check_registration.mjs",import.meta.url));
mkdirSync(directory);
const bad=[];
function damage(label,edit) {
    const doc=structuredClone(original);
    const nodes=doc.nodes.filter(n=>n.extras?.layer==="muscle");
    const primitive=doc.meshes[nodes[0].mesh].primitives[0];
    const binary=Buffer.from(raw.subarray(28+size));
    edit(doc,nodes,primitive,binary);
    const json=Buffer.from(JSON.stringify(doc));
    const padded=(json.length+3)&~3;
    const header=Buffer.from(raw.subarray(0,20));
    header.writeUInt32LE(28+padded+binary.length,8);
    header.writeUInt32LE(padded,12);
    const file=join(directory,label+".glb");
    writeFileSync(file,Buffer.concat([header,json,Buffer.alloc(padded-json.length,32),
        raw.subarray(20+size,28+size),binary]),{flag:"wx"});
    bad.push(file);
}
damage("atlas",doc=>{ doc.asset.extras.digest="0".repeat(64); });
damage("missing",(_,nodes)=>{ delete nodes.at(-1).mesh; });
damage("duplicate",(_,nodes)=>{ Object.assign(nodes[1],nodes[0]); });
damage("layer",(_,nodes)=>{ nodes[0].extras.layer="bone"; });
damage("id",(_,nodes)=>{ nodes[0].extras.id=nodes[1].extras.id; });
damage("truncated",({accessors},_,p)=>{
    for(const index of Object.values(p.attributes)) accessors[index].count--;
});
damage("disconnected",({accessors},_,p)=>{ accessors[p.indices].count-=3; });
damage("short-view",({accessors,bufferViews},_,p)=>{
    bufferViews[accessors[p.attributes.POSITION].bufferView].byteLength=4;
});
const escape=join(directory,"outside.glb");
damage("outside",({accessors,bufferViews},_,p,bytes)=>{
    const a=accessors[p.attributes.POSITION];
    const start=(bufferViews[a.bufferView].byteOffset??0)+(a.byteOffset??0);
    bytes.writeFloatLE(bytes.readFloatLE(start)+2,start);
});
// End with the valid input. None of the failures should hide later rows.
const run=spawnSync(process.execPath,[checker,"--muscles",...bad,source],{encoding:"utf8"});
assert.ifError(run.error);
assert.equal(run.status,1,run.stderr);
const lines=stream=>stream.trim().split("\n").map(line=>JSON.parse(line));
const errors=lines(run.stderr), reports=lines(run.stdout);
assert.deepEqual(errors.map(r=>r.file),bad.slice(0,-1));
assert(errors.every(r=>r.error));
assert.deepEqual(reports.map(r=>r.file),[escape,source]);
const [escaped,clean]=reports;
assert.equal(clean.outside+clean.ambiguous,0);
assert.equal(escaped.tested,clean.tested);
assert.equal(escaped.outside,1);
assert.equal(escaped.ambiguous,0);
console.log(JSON.stringify({source,sha256:clean.sha256,structures:clean.count,
    tested:clean.tested,malformed:errors.length,outside:escaped.outside,rejected:bad.length}));
