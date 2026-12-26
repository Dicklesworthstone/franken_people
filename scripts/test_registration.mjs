// Exercise the published checker on one passing muscle export and damaged copies.
// node scripts/test_registration.mjs MUSCLE_GLB NEW_DIRECTORY [--calf [--hamstrings]]
import assert from "node:assert/strict";
import {spawnSync} from "node:child_process";
import {mkdirSync, readFileSync, writeFileSync} from "node:fs";
import {join} from "node:path";
import {fileURLToPath} from "node:url";

const [source,directory,...options]=process.argv.slice(2);
assert(!options.length || (options[0]==="--calf" &&
    (options.length===1 || (options.length===2 && options[1]==="--hamstrings"))));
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
damage("missing",(_,nodes)=>{ delete nodes.find(n=>n.extras.id.endsWith("_R")).mesh; });
damage("missing-diaphragm",(_,nodes)=>{ delete nodes.find(n=>n.extras.id==="DIAPHRAGM").mesh; });
damage("duplicate-diaphragm",(doc,nodes)=>{
    const diaphragm=nodes.find(n=>n.extras.id==="DIAPHRAGM");
    doc.nodes.push(structuredClone(diaphragm));
});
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
if(options.length) {
    // Shorten only the view. The bytes after it are still in the GLB.
    for(const key of ["indices","values"]) damage("short-"+key,({accessors,bufferViews,meshes},nodes)=>{
        const draws=nodes.map(n=>meshes[n.mesh].primitives[0]);
        const target=draws.find(p=>p.targets?.length).targets[0];
        const {sparse}=accessors[target.POSITION], entry=sparse[key];
        const size=key==="values"?12:entry.componentType===5123?2:4;
        bufferViews[entry.bufferView].byteLength=(entry.byteOffset??0)+sparse.count*size-1;
    });
}
const malformed=bad.slice();
const escape=join(directory,"outside.glb");
damage("outside",({accessors,bufferViews},_,p,bytes)=>{
    const a=accessors[p.attributes.POSITION];
    const start=(bufferViews[a.bufferView].byteOffset??0)+(a.byteOffset??0);
    bytes.writeFloatLE(bytes.readFloatLE(start)+2,start);
});
const moved=[], thigh=[];
if(options.length) {
    // At a unilateral terminal bend, dropping only the calf targets
    // must expose tissue on that side. Keep the fitted shell untouched.
    damage("fixed-calf",({meshes},nodes)=>{
        for(const node of nodes) {
            const mesh=meshes[node.mesh];
            if(!mesh.primitives[0].targets) continue;
            if(mesh.extras.targetNames[0]==="Hamstring") {
                assert.deepEqual(mesh.extras.targetNames,["Hamstring"]);
                assert.deepEqual(mesh.weights,[1]);
                assert.equal(node.weights,undefined);
                thigh.push(node.name.split(" ")[0]);
                continue;
            }
            assert.deepEqual(mesh.extras.targetNames,["Calf"]);
            assert.deepEqual(mesh.weights,[1]);
            assert.equal(node.weights,undefined);
            moved.push(node.name.split(" ")[0]);
            mesh.weights=[0];
        }
        assert.equal(moved.length,3);
        const side=moved[0].at(-1);
        assert(["L","R"].includes(side));
        const muscles=["GASTROCNEMIUS_MEDIAL_HEAD","GASTROCNEMIUS_LATERAL_HEAD","SOLEUS"];
        assert.deepEqual(moved.sort(),muscles.map(id=>id+"_"+side).sort());
        if(thigh.length || options.includes("--hamstrings")) {
            assert.deepEqual(thigh.sort(),["BICEPS_FEMORIS_LONG_HEAD_"+side,"SEMITENDINOSUS_"+side]);
        }
    });
    // Independently silence just the posterior thigh on a short limb.
    if(options.includes("--hamstrings")) damage("fixed-thigh",({meshes},nodes)=>{
        for(const node of nodes) {
            if(thigh.includes(node.name.split(" ")[0])) meshes[node.mesh].weights=[0];
        }
    });
}
// End with the valid input. None of the failures should hide later rows.
const run=spawnSync(process.execPath,[checker,"--muscles",...bad,source],{encoding:"utf8"});
assert.ifError(run.error);
assert.equal(run.status,1,run.stderr);
const lines=stream=>stream.trim().split("\n").map(line=>JSON.parse(line));
const errors=lines(run.stderr), reports=lines(run.stdout);
assert.deepEqual(errors.map(r=>r.file),malformed);
assert(errors.every(r=>r.error));
assert.deepEqual(reports.map(r=>r.file),[...bad.slice(malformed.length),source]);
const escaped=reports[0], clean=reports.at(-1);
assert.equal(escaped.file,escape);
assert.equal(clean.count,53);
assert.equal(clean.records.filter(r=>r.name.split(" ")[0]==="DIAPHRAGM").length,1);
assert.equal(clean.outside+clean.ambiguous,0);
assert.equal(escaped.tested,clean.tested);
assert.equal(escaped.outside,1);
assert.equal(escaped.ambiguous,0);
// The low-storage bend sweep must see the same damaged vertex and the
// same complete inventory as the ordinary file-based check.
for (const row of [clean,escaped]) {
    const pipe=spawnSync(process.execPath,[checker,"--muscles","-"],
        {input:readFileSync(row.file),encoding:"utf8"});
    assert.ifError(pipe.error);
    assert.equal(pipe.status,row===clean?0:1,pipe.stderr);
    assert.equal(pipe.stderr,"");
    assert.deepEqual(JSON.parse(pipe.stdout),{...row,file:"-"});
}
for(const [index, parts] of [moved,thigh].slice(0,options.length).entries()) {
    const fixed=reports[index+1];
    assert.equal(fixed.tested,clean.tested);
    assert.equal(fixed.ambiguous,0);
    assert(fixed.outside>0);
    for(const row of fixed.records) {
        if(row.outside) assert(parts.includes(row.name.split(" ")[0]));
    }
}
console.log(JSON.stringify({source,sha256:clean.sha256,structures:clean.count,
    tested:clean.tested,malformed:errors.length,outside:escaped.outside,rejected:bad.length,
    ...(options.length ? {fixedCalfOutside:reports[1].outside} : {}),
    ...(options.includes("--hamstrings") ? {fixedThighOutside:reports[2].outside} : {})}));
