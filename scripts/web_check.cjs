// Exercise the public JS binding and pass the actual emitted bytes to Khronos glTF Validator.
const {createHash}=require('node:crypto');
const {spawnSync}=require('node:child_process');
const hash=bytes=>createHash('sha256').update(bytes).digest('hex');
const fs=require('node:fs'), path=require('node:path'), assert=require('node:assert/strict');
const [modulePath,validatorPath,...motions]=process.argv.slice(2);
const option=motions.indexOf('--native');
const trailing=option<0?[]:motions.splice(option);
if(trailing.length)assert(trailing.length===3,'append --native PEOPLE NEW_DIRECTORY');
const native=trailing[1],folder=native&&path.resolve(trailing[2]);
const fp=require(path.resolve(modulePath));
const validator=validatorPath?require(path.resolve(validatorPath)):require('gltf-validator');
const atlas=fs.readFileSync(path.resolve(__dirname,'../assets/anatomy.fpsolid'));
const facts=JSON.parse(fs.readFileSync(path.resolve(__dirname,'../assets/body.json')));
const examples=["34y man 5'11 185lb 12% fat long legs","26y woman 165cm 60kg","8y boy 128cm 26kg","3.5y girl 37.5lb normal height"];
async function verify(bytes,name){
    const report=await validator.validateBytes(bytes,{maxIssues:25});
    const {numErrors,numWarnings,messages}=report.issues;
    console.log(JSON.stringify({name,bytes:bytes.length,numErrors,numWarnings,messages:messages.slice(0,3)}));
    assert.equal(numErrors,0);
    assert.equal(numWarnings,0);
}
async function warnings(model,person,fit,motion){
    const clip=motion?.clip??JSON.parse(fs.readFileSync(path.join(__dirname,'../crates/fp-cli/tests/playback_clip.json')));
    assert.equal(typeof clip.note,'string');
    const saved=motion??{schema:'frankenpeople.motion/1',clip,request:person.request,fps:10,
        model:fit.model,basis_sha256:fit.basis_sha256,report:{note:'wrong',inherited_evidence:true}};
    for(const [operation,input] of [['animate',clip],['animate_portrait',saved]]){
        const bytes=model[operation](JSON.stringify(input),1,20);
        const out=Buffer.from(bytes.buffer,bytes.byteOffset,bytes.byteLength);
        assert.equal(out.readUInt32LE(8),bytes.length);
        const doc=JSON.parse(out.subarray(20,20+out.readUInt32LE(12)));
        const {note,playback:p}=doc.asset.extras;
        assert.equal(note,clip.note);
        assert.equal(p.source.kind,input===clip?'bare':'motion_document');
        assert.equal(p.source.fit_id,input===clip?null:person.id);
        assert.equal(p.fit_id,person.id);
        assert.equal(p.rate_changed,input===clip?null:saved.fps!==20);
        assert.equal(p.retargeted,input===clip?null:false);
        if(!motion)assert.equal(p.samples,5);
        assert.equal(p.duration_s,clip.keys.at(-1).time_s);
        assert.equal(p.fps,20);
        assert.equal(p.scope,'kinematics_only');
        assert.equal(p.inherited_evidence,false);
        await verify(bytes,operation+'-note');
    }
    const replay=value=>model.animate(JSON.stringify(value),1,10);
    assert.throws(()=>replay({...saved,basis_sha256:'0'.repeat(64)}),/model_mismatch/);
    assert.throws(()=>replay({...clip,note:'é'.repeat(1001)}),/2000|2,000/);
}
// Compare the fitted surface in metres, before skinning. Native and
// Wasm builds can round differently even for the same input document.
function unpack(bytes){
    const file=Buffer.from(bytes.buffer,bytes.byteOffset,bytes.byteLength);
    assert.equal(file.toString('ascii',0,4),'glTF');
    assert.equal(file.readUInt32LE(4),2);
    assert.equal(file.readUInt32LE(8),file.length);
    const end=20+file.readUInt32LE(12);
    const doc=JSON.parse(file.toString('utf8',20,end));
    assert.equal(end+8+file.readUInt32LE(end),file.length);
    return {file,end,doc};
}

function surface(bytes,fit){
    const {file,end,doc}=unpack(bytes);
    assert.equal(doc.asset.extras.shapeBasis,fit.basis_sha256);
    assert.equal(doc.meshes.length,1);
    assert.equal(doc.meshes[0].primitives.length,1);
    const mesh=doc.meshes[0].primitives[0];
    function block(i,type,component,count,size){
        const a=doc.accessors[i],view=doc.bufferViews[a.bufferView];
        assert.deepEqual([a.type,a.componentType,a.count],[type,component,count]);
        assert(!a.sparse&&!view.byteStride&&view.buffer===0);
        const begin=end+8+(view.byteOffset??0)+(a.byteOffset??0);
        const result=file.subarray(begin,begin+size*count);
        assert.equal(result.length,size*count);
        return result;
    }
    const indices=block(mesh.indices,'SCALAR',5125,3*fit.triangles,4);
    const positions=block(mesh.attributes.POSITION,'VEC3',5126,fit.vertices,12);
    return {indices,positions,program:doc.asset.extras.program};
}

function nativeCheck(folder,i,desc,model,bytes){
    const save=(ext,b)=>fs.writeFileSync(path.join(folder,i+ext),b,{flag:'wx'});
    const target=path.join(folder,i+'.glb');
    const argv=['create',desc,'--json','-o',target];
    const p=spawnSync(native,argv,{timeout:240000,maxBuffer:4*1024*1024});
    if(p.error)throw p.error;
    save('.json',p.stdout);
    save('.err',p.stderr);
    save('.command.json',JSON.stringify({native,argv,status:p.status,signal:p.signal}));
    assert.equal(p.status,0,p.stderr.toString());
    const response=JSON.parse(p.stdout);
    assert.equal(response.schema,'frankenpeople.cli/1');
    assert(response.ok&&response.data.artifact.published);
    const cli=response.data;
    const {person,fit,schema}=JSON.parse(model.inspect());
    assert.equal(schema,'frankenpeople.inspect/1');
    assert.equal(cli.person.id,person.id);
    assert.deepEqual(Object.keys(cli.fit).sort(),Object.keys(fit).sort());
    for(const field of ['model','basis_sha256','vertices','triangles','joints']){
        assert.equal(cli.fit[field],fit[field],field);
    }
    for(const [i,limit] of fit.elbow_limits.entries()){
        const other=cli.fit.elbow_limits[i];
        assert.equal(other.side,limit.side);
        assert.equal(other.max_deg,limit.max_deg);
        for(const section of ['uncompressed','compression_end']){
            for(const key of ['radius_m','upper_deg','forearm_deg','contact_deg']){
                assert(Math.abs(other[section][key]-limit[section][key])<1e-9,limit.side+' '+section+' '+key);
            }
        }
    }
    const held=fp.Model.from_json(p.stdout);
    try{assert.equal(held.inspect(),model.inspect());}finally{held.free();}
    const glb=fs.readFileSync(target);
    assert.equal(hash(glb),cli.artifact.sha256);
    const a=surface(glb,fit),b=surface(bytes,fit);
    assert(a.indices.equals(b.indices),'different index buffers');
    let maxM=0,low=Infinity,high=-Infinity;
    for(let k=0;k<a.positions.length;k+=4){
        const x=a.positions.readFloatLE(k),y=b.positions.readFloatLE(k);
        maxM=Math.max(maxM,Math.abs(x-y));
        if(k%12===4){low=Math.min(low,y);high=Math.max(high,y);}
    }
    const measured={max_coordinate_m:maxM,height_span_error_m:Math.abs(high-low-fit.height_m),
        height_residual_difference_m:Math.abs(cli.fit.height_error_m-fit.height_error_m),
        mass_residual_difference_kg:Math.abs(cli.fit.mass_error_kg-fit.mass_error_kg)};
    // One micrometre for positions stored as binary32. Compare the
    // binary64 fit residuals with the model's height and mass limits.
    const limits={max_coordinate_m:1e-6,height_span_error_m:1e-6,
        height_residual_difference_m:1e-10,mass_residual_difference_kg:1e-6};
    const report={id:person.id,model:fit.model,basis:fit.basis_sha256,vertices:fit.vertices,
        triangles:fit.triangles,joints:fit.joints,indices_sha256:hash(a.indices),node:process.version,
        native:a.program,wasm:b.program,glb_sha256:[hash(glb),hash(bytes)],measured,limits};
    save('.comparison.json',JSON.stringify(report,null,2));
    for(const key of Object.keys(limits))assert(measured[key]<=limits[key],key);
}

function rejects(call,code){
    assert.throws(call,reason=>{
        const {ok,error}=JSON.parse(reason);
        assert.equal(ok,false);
        assert.equal(error.code,code);
        assert(error.message&&error.hint);
        return true;
    });
}

// Check the same fitted stop at each public Wasm entry point. Include
// an adult whose contact limit lies below the generic hinge ceiling.
function elbowStops(model,fit){
    const json=JSON.stringify;
    assert.deepEqual(fit.elbow_limits.map(l=>l.side),['left','right']);
    for(const {side,max_deg:stop,compression_end} of fit.elbow_limits){
        const key=side+'.elbow';
        const pose=a=>({support:'free',angles_deg:{[key]:a}});
        const clip=a=>json({keys:[{time_s:0,pose:pose(0)},{time_s:.25,pose:pose(a)}],easing:'linear'});
        assert.equal(stop,Math.min(145,Math.floor(compression_end.contact_deg*10)/10));
        const joints=JSON.parse(model.joints(json(pose(stop)))).landmarks;
        const target=joints.find(j=>j.name==='upperarm01.'+side[0].toUpperCase()).head_m;
        const reach=a=>json({pose:pose(a),nearest:true,trunk:false,goals:[{side,target_m:target,site:'wrist'}]});
        const result=JSON.parse(model.reach(reach(stop)));
        assert(result.pose.angles_deg[key]<=stop+1e-9);
        if(stop<145)assert(result.reach.active_limits.includes(side+'.forearm_contact'));
        const past=stop+1;
        rejects(()=>model.joints(json(pose(past))),'joint_limit');
        rejects(()=>model.pose(json(pose(past))),'joint_limit');
        rejects(()=>model.reach(reach(past)),'joint_limit');
        rejects(()=>model.animate(clip(past),.25,8),'joint_limit');
    }
}

async function portraitTarget(model,i){
    const source=JSON.stringify({angles_deg:{gaze:8},expression:{'right.lid_tighten':.12}});
    const goal=[-.04,-.85,i===0?1.65:1.53];
    const aimed=model.look_at(source,...goal);
    const {angles_deg,expression}=JSON.parse(aimed);
    assert.equal(angles_deg.gaze,8);
    assert.equal(expression['right.lid_tighten'],.12);
    assert(angles_deg.eyes<0&&angles_deg.converge>0);
    rejects(()=>model.look_at(source,0,1,1.6),'invalid_target');
    rejects(()=>model.look_at(source,2,-.5,1.6),'joint_limit');
    rejects(()=>model.look_at(source,NaN,-1,1.6),'out_of_range');
    for(const key of ['eyes','eyes_up','converge']){
        const conflict=JSON.stringify({angles_deg:{[key]:0}});
        rejects(()=>model.look_at(conflict,...goal),'invalid_pose');
    }
    assert.equal(model.look_at(source,...goal),aimed);
    await verify(model.portrait(aimed),i+'-portrait-target');
    // A downward target drives both free edges. An independent wink
    // remains on the authored side. Exercise the portrait exporter too.
    const low=JSON.stringify({expression:{'left.lid_close':.25}});
    const down=model.look_at(low,0,-1,goal[2]-.24);
    const {angles_deg:{eyes_up:pitch},expression:lids}=JSON.parse(down);
    assert(pitch<0&&pitch>=-25);
    for(const side of ['left','right']){
        assert(Math.abs(lids[side+'.lid_follow']+pitch/25)<1e-9);
    }
    assert.equal(lids['left.lid_close'],.25);
    assert.equal(lids['right.lid_close']??0,0);
    await verify(model.portrait(down),i+'-portrait-down');
}

async function fists(model,i){
    // Stagger the fists so each knuckle target has to be present on
    // its own. Keep the thumb separate from the long-finger curl.
    const keys=[[],['left'],['left','right'],['right'],[]].map((sides,k)=>{
        const angles_deg={};
        for(const side of sides){
            for(const digit of ['index','middle','ring','little'])angles_deg[side+'.'+digit]=90;
            angles_deg[side+'.thumb']=40;
        }
        return {time_s:k*.25,pose:{support:'free',angles_deg}};
    });
    const bytes=model.animate(JSON.stringify({keys,easing:'linear'}),1,24);
    await verify(bytes,i+'-fists');
    const {doc}=unpack(bytes);
    const mesh=doc.meshes[0];
    const names=mesh.extras.targetNames;
    const weights=doc.animations[0].channels.find(c=>c.target.path==='weights');
    assert(weights);
    const sampler=doc.animations[0].samplers[weights.sampler];
    for(const side of ['L','R']){
        const index=names.indexOf('Knuckles.'+side);
        assert(index>=0);
        const target=mesh.primitives[0].targets[index];
        for(const key of ['POSITION','NORMAL']){
            assert(doc.accessors[target[key]].sparse.count>0);
        }
    }
    assert.equal(doc.accessors[sampler.output].count,25*names.length);
}

function openAtlas(options){
    assert.equal(options.anatomy.bytes,atlas.length);
    assert.equal(options.anatomy.sha256,hash(atlas));
    assert.equal(options.limits.input_bytes,1<<20);
    rejects(()=>new fp.Anatomy(atlas.subarray(1)),'asset');
    rejects(()=>new fp.Anatomy(new Uint8Array(atlas.length+1)),'asset');
    rejects(()=>fp.Model.from_json(Uint8Array.of(255)),'invalid_json');
    rejects(()=>fp.Model.from_json(new Uint8Array(options.limits.input_bytes+1)),'too_large');
    const local=Uint8Array.from(atlas);
    const library=new fp.Anatomy(local);
    local[local.length-1]^=1;
    rejects(()=>new fp.Anatomy(local),'asset');
    // The admitted bytes must survive mutation of the caller's entire buffer.
    local.fill(0);
    return library;
}

function checkReuse(library,model){
    const {person,fit}=JSON.parse(model.inspect());
    const saved={schema:'frankenpeople.subject/1',request:person.request,
        model:fit.model,basis_sha256:fit.basis_sha256};
    const restore=doc=>fp.Model.from_json(Buffer.from(JSON.stringify(doc)));
    rejects(()=>restore({...saved,schema:'frankenpeople.subject/999'}),'invalid_request');
    rejects(()=>restore({...saved,model:'frankenpeople.body/999'}),'model_mismatch');
    rejects(()=>restore({...saved,basis_sha256:'0'.repeat(64)}),'model_mismatch');
    const fresh=restore(saved);
    try{
        assert.equal(fresh.inspect(),model.inspect());
        rejects(()=>model.anatomy(new Uint8Array(),'{}'),'usage');
        rejects(()=>model.anatomy(new Uint8Array(),'{'),'invalid_json');
        rejects(()=>library.glb(fresh,'{"file":"unavailable"}'),'usage');
        rejects(()=>library.glb(fresh,'{"search":["unknown anatomy"]}'),'not_found');
        rejects(()=>library.glb(fresh,' '.repeat((1<<20)+1)),'too_large');
        for(const pose of ['stand','squat']){
            const query=JSON.stringify({pose,search:['femur']});
            const once=model.anatomy(atlas,query);
            assert.deepEqual(library.glb(model,query),once);
            assert.deepEqual(library.glb(fresh,query),once);
        }
    }finally{fresh.free();}
}

async function main(){
    const options=JSON.parse(fp.capabilities());
    assert.equal(options.basis_sha256,facts.sha256);
    assert.equal(options.limits.note_utf8_bytes,2000);
    assert(options.animation.includes('animate_portrait'));
    if(folder)fs.mkdirSync(folder);
    const library=openAtlas(options);
    try{
        await exercises(library);
    }finally{library.free();}
}

async function exercises(library){
    // Optional motion documents written by people animate, including
    // playback of the clip saved by the separate, locked fp-mbd build.
    for(const file of motions){
        const saved=JSON.parse(fs.readFileSync(file));
        assert.equal(saved.schema,'frankenpeople.motion/1');
        const model=new fp.Model(JSON.stringify(saved.request));
        try{
            const {fit,person}=JSON.parse(model.inspect());
            await warnings(model,person,fit,saved);
        }finally{model.free();}
    }
    const heavy=new fp.Model('28y man 178cm 130kg');
    try{
        const {fit}=JSON.parse(heavy.inspect());
        assert(fit.elbow_limits.every(limit=>limit.max_deg<145));
        elbowStops(heavy,fit);
    }finally{heavy.free();}
    for(const [i,desc] of examples.entries()){
        const model=new fp.Model(desc);
        try{
            const {fit,person}=JSON.parse(model.inspect());
            assert.equal(fit.vertices,facts.vertices);
            assert.equal(fit.joints,facts.joints);
            assert(Math.abs(fit.height_error_m)<1e-10 && Math.abs(fit.mass_error_kg)<1e-6);
            assert.throws(()=>model.pose('{"angles_deg":{"left.knee":-4}}'),/joint_limit/);
            assert.throws(()=>model.anatomy(atlas.subarray(1),'{"layers":["bone"]}'),/asset/);
            checkReuse(library,model);
            if(i===0)await warnings(model,person,fit);
            if(i<2){
                elbowStops(model,fit);
                await portraitTarget(model,i);
                await fists(model,i);
            }
            for(const pose of ['stand','piano']){
                const bytes=model.pose(pose);
                await verify(bytes,i+'-'+pose);
                if(folder&&pose==='stand')nativeCheck(folder,i,desc,model,bytes);
            }
            for(const clip of ['plie','squat'])await verify(model.animate(clip,2.5,24),i+'-'+clip);
            await verify(model.anatomy(atlas,'{"layers":["all"],"overlay":true}'),i+'-layers');
        }finally{model.free();}
    }
}
main().catch(e=>{console.error(e);process.exitCode=1});
