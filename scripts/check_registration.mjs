// Independent first-frame check on a FrankenPeople anatomy GLB with --overlay.
// Apply serialized skin matrices. Compare three oblique ray counts in 2D grids.
// This is a check on discrete containment, never a certification of correspondence.
// A single '-' reads one binary GLB from stdin.
import { readFileSync } from "node:fs";
import { createHash } from "node:crypto";
import { inflateSync } from "node:zlib";
import assert from "node:assert/strict";

const rolling=/^((RADIUS|ULNA|CLAVICLE)_[LR]|STERNUM|[LTC]\d+|(RIB|CARTILAGE)_\d+_[LR])$/;
// A disc hangs between two bones, on a skin of its own.
const hung=/^DISC_[LTC]\d+$/;

function decode(buffer) {
    assert.equal(buffer.readUInt32LE(0),0x46546c67);
    assert.equal(buffer.readUInt32LE(4),2);
    assert.equal(buffer.readUInt32LE(8),buffer.length);
    const n=buffer.readUInt32LE(12);
    assert.equal(buffer.readUInt32LE(16),0x4e4f534a);
    assert.equal(buffer.readUInt32LE(20+n),buffer.length-28-n);
    assert.equal(buffer.readUInt32LE(24+n),0x004e4942);
    const doc=JSON.parse(buffer.subarray(20,20+n));
    const bytes=buffer.subarray(28+n);
    function view(index) {
        const a=doc.accessors[index], b=doc.bufferViews[a.bufferView];
        const type={5121:Uint8Array,5123:Uint16Array,5125:Uint32Array,5126:Float32Array}[a.componentType];
        assert.equal(b.byteStride, undefined);
        const count=a.count*{VEC3:3,VEC4:4,SCALAR:1,MAT4:16}[a.type];
        const start=b.byteOffset??0, offset=a.byteOffset??0;
        assert(a.count>0 && Number.isSafeInteger(a.count));
        assert(start>=0 && offset>=0 && b.buffer===0 && start+b.byteLength<=bytes.length);
        assert(offset+count*type.BYTES_PER_ELEMENT<=b.byteLength,"Accessor exceeds its buffer view");
        return new type(bytes.buffer,bytes.byteOffset+start+offset,count);
    }
    function product(a,b) {
        const out=new Float64Array(16);
        for(let i=0;i<4;i++)for(let j=0;j<4;j++)for(let k=0;k<4;k++)
            out[i+4*j]+=a[i+4*k]*b[k+4*j];
        return out;
    }
    const discs=doc.nodes.filter(n=>hung.test(n.extras?.id??"")).length;
    assert.equal(doc.skins.length,1+discs);
    const skin=doc.skins[0], inverse=view(skin.inverseBindMatrices);
    const palette=Array(skin.joints.length);
    function own({rotation:[x,y,z,w],translation}) {
        return [1-2*(y*y+z*z),2*(x*y+w*z),2*(x*z-w*y),0,
            2*(x*y-w*z),1-2*(x*x+z*z),2*(y*z+w*x),0,
            2*(x*z+w*y),2*(y*z-w*x),1-2*(x*x+y*y),0,
            ...translation,1];
    }
    function visit(i,parent) {
        const node=doc.nodes[i], local=own(node);
        const world=parent ? product(parent,local) : local;
        const j=skin.joints.indexOf(i);
        assert(j>=0);
        palette[j]=product(world,inverse.subarray(16*j,16*j+16));
        for(const child of node.children??[]) visit(child,world);
    }
    visit(skin.skeleton,null);
    function posed(node) {
        // No joint of the rig moves like the radius or the ulna. They bring their own motion.
        const free=rolling.test(node.extras.id??"");
        const between=hung.test(node.extras.id??"") && doc.skins[node.skin];
        if(between) {
            const root=doc.nodes[between.skeleton];
            assert(node.skin>0 && between.name===node.extras.id && between.joints.length===2,node.name);
            assert.deepEqual(root.children,between.joints);
            assert(!root.rotation && !root.translation && !("inverseBindMatrices" in between),node.name);
        } else assert.equal(node.skin,free?undefined:0,node.name);
        const bones=between ? between.joints.map(i=>own(doc.nodes[i])) : palette;
        const mesh=doc.meshes[node.mesh], p=mesh.primitives[0];
        assert.equal(mesh.primitives.length,1,node.name);
        assert.equal(p.mode??4,4,node.name);
        const {POSITION,JOINTS_0,WEIGHTS_0}=p.attributes;
        const points=new Float64Array(view(POSITION));
        assert.equal(points.length%3,0);
        const alone=free && own(node);
        if(free) {
            assert(!JOINTS_0 && !WEIGHTS_0 && !p.targets,node.name);
            assert(Math.abs(Math.hypot(...node.rotation)-1)<1e-5,node.name);
        }
        const joints=free ? new Uint8Array(points.length/3*4) : view(JOINTS_0);
        const weights=free ? Float32Array.from(joints,(_,i)=>i%4?0:1) : view(WEIGHTS_0);
        assert.equal(joints.length,points.length/3*4);
        assert.equal(joints.length,weights.length);
        for(const [i,target] of (p.targets??[]).entries()){
            const a=doc.accessors[target.POSITION],s=a.sparse;
            assert(s && !('bufferView' in a) && [5123,5125].includes(s.indices.componentType));
            const Row=s.indices.componentType===5123?Uint16Array:Uint32Array;
            assert.equal(a.count,points.length/3);
            assert.equal(a.type,"VEC3");
            assert.equal(a.componentType,5126);
            assert(Number.isSafeInteger(s.count) && s.count>0 && s.count<=a.count);
            const array=(entry,Type,count)=>{
                const b=doc.bufferViews[entry.bufferView];
                const start=b.byteOffset??0, offset=entry.byteOffset??0;
                assert(start>=0 && offset>=0 && b.buffer===0 && start+b.byteLength<=bytes.length);
                assert(offset+count*Type.BYTES_PER_ELEMENT<=b.byteLength,"Sparse data exceeds its buffer view");
                return new Type(bytes.buffer,bytes.byteOffset+start+offset,count);
            };
            const rows=array(s.indices,Row,s.count);
            const delta=array(s.values,Float32Array,3*s.count);
            const amount=(node.weights??mesh.weights)[i];
            for(const [j,index] of rows.entries()){
                assert(index<a.count && (!j || rows[j-1]<index));
                for(let k=0;k<3;k++)points[3*index+k]+=delta[3*j+k]*amount;
            }
        }
        const v=new Float64Array(points.length);
        for(let i=0,j=0;i<points.length;i+=3,j+=4){
            let total=0;
            for(let k=0;k<4;k++){
                const m=alone||bones[joints[j+k]], weight=weights[j+k];
                if(!weight) continue;
                total+=weight;
                for(let axis=0;axis<3;axis++)v[i+axis]+=weight*(m[axis]*points[i]+m[axis+4]*points[i+1]+m[axis+8]*points[i+2]+m[axis+12]);
            }
            assert(Math.abs(total-1)<1e-5);
            assert(Number.isFinite(v[i]+v[i+1]+v[i+2]));
        }
        const tri=view(p.indices);
        assert.equal(tri.length%3,0,node.name);
        const used=new Uint8Array(points.length/3);
        for(const i of tri) {
            if(i>=used.length) throw Error("Invalid triangle index in "+node.name);
            used[i]=1;
        }
        assert(!used.includes(0),"Unused vertex in "+node.name);
        return {v,tri};
    }
    return {doc,posed};
}

function grid({v:source,tri},tiltX,tiltY) {
    // Shear the point and surface by the same area-preserving transform.
    // This avoids coincident projected edges along bilateral symmetry axes.
    const v=source.slice();
    for(let i=0;i<v.length;i+=3){
        v[i]+=v[i+2]*tiltX;
        v[i+1]+=v[i+2]*tiltY;
    }
    const cells=new Map(), step=0.01;
    const index=x=>Math.floor(x/step), key=(x,y)=>x+y*1048576;
    for(let t=0;t<tri.length;t+=3) {
        const i=3*tri[t],j=3*tri[t+1],k=3*tri[t+2];
        const lo=axis=>index(Math.min(v[i+axis],v[j+axis],v[k+axis]));
        const hi=axis=>index(Math.max(v[i+axis],v[j+axis],v[k+axis]));
        const ax=v[i],ay=v[i+1],bx=v[j]-ax,by=v[j+1]-ay,cx=v[k]-ax,cy=v[k+1]-ay;
        const area=bx*cy-by*cx;
        if(Math.abs(area)<1e-18) continue;
        const face={i,j,k,ax,ay,bx,by,cx,cy,area};
        for(let x=lo(0);x<=hi(0);x++)for(let y=lo(1);y<=hi(1);y++){
            const id=key(x,y);
            if(!cells.has(id)) cells.set(id,[]);
            cells.get(id).push(face);
        }
    }
    return (x,y,z)=>{
        x+=tiltX*z;
        y+=tiltY*z;
        let winding=0, front=false,back=false;
        for(const f of cells.get(key(index(x),index(y)))??[]){
            const dx=x-f.ax,dy=y-f.ay;
            const b=(dx*f.cy-dy*f.cx)/f.area,c=(dy*f.bx-dx*f.by)/f.area,a=1-b-c;
            if(a<0||b<0||c<0)continue;
            const h=a*v[f.i+2]+b*v[f.j+2]+c*v[f.k+2];
            if(h>z){winding+=Math.sign(f.area);front=true;}
            else back=true;
        }
        return {winding,bracketed:front&&back};
    };
}

// Check the identity and size of every draw against the same packed
// Sculta catalogue before testing its vertices. A truncated accessor
// can otherwise omit precisely the points which escaped the envelope.
function catalogue() {
    const raw=readFileSync(new URL("../assets/anatomy.fpsolid",import.meta.url));
    assert.equal(raw.toString("ascii",0,8),"SCLANAT2");
    const index=JSON.parse(inflateSync(raw.subarray(12,12+raw.readUInt32LE(8))));
    const parts=new Map(index.parts.map(p=>[p.id,p]));
    assert.equal(parts.size,index.parts.length,"Duplicate packed part");
    return {digest:createHash("sha256").update(raw).digest("hex"),parts};
}

function inventory(doc,parts,atlas) {
    assert.equal(doc.asset.extras.digest,atlas.digest,"Different atlas");
    const missing=new Map(expected);
    for(const node of parts.slice(1)) {
        const id=node.extras.id, source=atlas.parts.get(id);
        assert(source && missing.delete(id),"Unexpected or duplicate structure "+id);
        assert.equal(node.name.split(" ")[0],id);
        assert.equal(node.extras.layer,expected.get(id),id);
        assert.equal(source.layer,expected.get(id),id);
        const mesh=doc.meshes[node.mesh];
        assert.equal(mesh.name,node.name,id);
        const [p]=mesh.primitives;
        assert.equal(doc.accessors[p.indices].count,3*source.triangles,id);
        for(const key of rolling.test(id) ? ["POSITION"] : ["POSITION","JOINTS_0","WEIGHTS_0"])
            assert.equal(doc.accessors[p.attributes[key]].count,source.vertices,id+" "+key);
    }
    assert.equal(missing.size,0,"Missing "+[...missing.keys()].join(", "));
}

function inspect(file) {
    const bytes=readFileSync(file==="-" ? 0 : file), {doc,posed}=decode(bytes);
    const parts=doc.nodes.filter(n=>n.mesh!==undefined);
    assert.equal(parts[0].extras.fittedEnvelope,true,"Supply an anatomy --overlay GLB.");
    if(atlas) inventory(doc,parts,atlas);
    const surface=posed(parts[0]);
    const probes=[[.314159,-.271828],[-.334545,.453984],[.163285,.822418]].map(t=>grid(surface,...t));
    const records=parts.slice(1).map(node=>{
        const {v}=posed(node);
        let outside=0,ambiguous=0,overlapped=0,recessed=0;
        for(let i=0;i<v.length;i+=3) {
            const results=probes.map(winding=>winding(v[i],v[i+1],v[i+2]));
            const h=results[0];
            if(results.some(q=>q.winding!==h.winding)){ambiguous++;continue;}
            if(!h.winding){outside++;if(h.bracketed)recessed++;}
            // All rays agree that the skin covers this point more than once or inside out.
            else if(h.winding!==1){ambiguous++;overlapped++;}
        }
        return {name:node.name,layer:node.extras.layer,tested:v.length/3,outside,ambiguous,overlapped,recessed,exposed:outside-recessed};
    });
    const sum=k=>records.reduce((n,r)=>n+r[k],0);
    const source=doc.asset.extras;
    return {file,sha256:createHash("sha256").update(bytes).digest("hex"),
        atlas_sha256:source.digest,subject:source.registration.body_id,transfer:source.registration.method,
        method:"GLB skin and three independent oblique ray windings in the first frame",count:records.length,
        tested:sum("tested"),outside:sum("outside"),ambiguous:sum("ambiguous"),overlapped:sum("overlapped"),
        recessed:sum("recessed"),exposed:sum("exposed"),
        records:records.sort((a,b)=>b.outside-a.outside)};
}
const mode=process.argv[2];
const knees=mode==="--knees"||mode==="--asymmetric";
const thighs=mode==="--thighs"||mode==="--asymmetric";
const pelvis=mode==="--pelvis";
const muscles=mode==="--muscles";
const arms=mode==="--arms";
const files=process.argv.slice(knees||thighs||pelvis||muscles||arms?3:2);
if(!files.length) throw Error("Supply a GLB with a fitted envelope");
if(files.includes("-") && files.length!==1) throw Error("Supply only one GLB on stdin");
const expected=new Map();
function requirePair(layer,...names) {
    for(const name of names) for(const side of ["L","R"]) expected.set(name+"_"+side,layer);
}
if(knees) requirePair("bone","FEMUR","FIBULA","PATELLA","TIBIA");
if(thighs) requirePair("muscle","ADDUCTOR_MAGNUS","BICEPS_FEMORIS_LONG_HEAD","BICEPS_FEMORIS_SHORT_HEAD");
if(pelvis) {
    requirePair("bone","HIP_BONE");
    requirePair("cartilage","ACETABULAR_CARTILAGE","ACETABULAR_LABRUM","SACROILIAC_CARTILAGE");
    expected.set("PUBIC_SYMPHYSIS","cartilage");
}
const atlas=knees||thighs||pelvis||muscles||arms ? catalogue() : null;
if(muscles) {
    const names=new Set();
    // A midline part such as the diaphragm has the concept's own id.
    // A sided concept still requires both halves, even if one is absent.
    for(const {id,layer,concept} of atlas.parts.values()) {
        if(layer!=="muscle") continue;
        if(id===concept) expected.set(id,layer);
        else names.add(concept);
    }
    assert(names.size>0,"No muscle layer");
    requirePair("muscle",...names);
}
if(arms) {
    // Shoulder girdle, arm and hand. The joints of the arms are 48 to 99.
    for(const {id,layer,main_joint:j} of atlas.parts.values())
        if(layer==="bone" && j>=48 && j<100) expected.set(id,layer);
    // 32 bones and two sesamoids a side.
    assert.equal(expected.size,68,"Bones of both arms");
}
for(const file of files) {
    try {
        const report=inspect(file);
        console.log(JSON.stringify(report));
        if(expected.size && (report.outside || report.ambiguous)) process.exitCode=1;
    } catch(error) {
        console.error(JSON.stringify({file,error:error.message}));
        process.exitCode=1;
    }
}
