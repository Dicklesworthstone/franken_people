// Exercise the public JS binding and pass the actual emitted bytes to Khronos glTF Validator.
const fs=require('node:fs'), path=require('node:path'), assert=require('node:assert/strict');
const [modulePath,validatorPath,...motions]=process.argv.slice(2);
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
async function main(){
    const options=JSON.parse(fp.capabilities());
    assert.equal(options.basis_sha256,facts.sha256);
    assert.equal(options.limits.note_utf8_bytes,2000);
    assert(options.animation.includes('animate_portrait'));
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
    for(const [i,desc] of examples.entries()){
        const model=new fp.Model(desc);
        try{
            const {fit,person}=JSON.parse(model.inspect());
            assert.equal(fit.vertices,facts.vertices);
            assert.equal(fit.joints,facts.joints);
            assert(Math.abs(fit.height_error_m)<1e-10 && Math.abs(fit.mass_error_kg)<1e-6);
            assert.throws(()=>model.pose('{"angles_deg":{"left.knee":-4}}'),/joint_limit/);
            assert.throws(()=>model.anatomy(atlas.subarray(1),'{"layers":["bone"]}'),/asset/);
            if(i===0)await warnings(model,person,fit);
            for(const pose of ['stand','piano'])await verify(model.pose(pose),i+'-'+pose);
            for(const clip of ['plie','squat'])await verify(model.animate(clip,2.5,24),i+'-'+clip);
            await verify(model.anatomy(atlas,'{"layers":["all"],"overlay":true}'),i+'-layers');
        }finally{model.free();}
    }
}
main().catch(e=>{console.error(e);process.exitCode=1});
