// Independent first-frame check on a FrankenPeople anatomy GLB with --overlay.
// Apply serialized skin matrices. Compare three oblique ray counts in 2D grids.
// This is a check on discrete containment, never a certification of correspondence.
import { readFileSync } from "node:fs";
import { createHash } from "node:crypto";
import assert from "node:assert/strict";

function decode(buffer) {
    assert.equal(buffer.readUInt32LE(0),0x46546c67);
    assert.equal(buffer.readUInt32LE(4),2);
    assert.equal(buffer.readUInt32LE(8),buffer.length);
    const n=buffer.readUInt32LE(12);
    const doc=JSON.parse(buffer.subarray(20,20+n));
    const bytes=buffer.subarray(28+n);
    function view(index) {
        const a=doc.accessors[index], b=doc.bufferViews[a.bufferView];
        const type={5121:Uint8Array,5123:Uint16Array,5125:Uint32Array,5126:Float32Array}[a.componentType];
        assert.equal(b.byteStride, undefined);
        return new type(bytes.buffer, bytes.byteOffset+(b.byteOffset??0)+(a.byteOffset??0),
            a.count*{VEC3:3,VEC4:4,SCALAR:1,MAT4:16}[a.type]);
    }
    function product(a,b) {
        const out=new Float64Array(16);
        for(let i=0;i<4;i++)for(let j=0;j<4;j++)for(let k=0;k<4;k++)
            out[i+4*j]+=a[i+4*k]*b[k+4*j];
        return out;
    }
    assert.equal(doc.skins.length,1);
    const skin=doc.skins[0], inverse=view(skin.inverseBindMatrices);
    const palette=Array(skin.joints.length);
    function visit(i,parent) {
        const node=doc.nodes[i];
        const [x,y,z,w]=node.rotation;
        const local=[1-2*(y*y+z*z),2*(x*y+w*z),2*(x*z-w*y),0,
            2*(x*y-w*z),1-2*(x*x+z*z),2*(y*z+w*x),0,
            2*(x*z+w*y),2*(y*z-w*x),1-2*(x*x+y*y),0,
            ...node.translation,1];
        const world=parent ? product(parent,local) : local;
        const j=skin.joints.indexOf(i);
        assert(j>=0);
        palette[j]=product(world,inverse.subarray(16*j,16*j+16));
        for(const child of node.children??[]) visit(child,world);
    }
    visit(skin.skeleton,null);
    function posed(node) {
        const mesh=doc.meshes[node.mesh], p=mesh.primitives[0];
        const {POSITION,JOINTS_0,WEIGHTS_0}=p.attributes;
        const points=new Float64Array(view(POSITION)), joints=view(JOINTS_0), weights=view(WEIGHTS_0);
        for(const [i,target] of (p.targets??[]).entries()){
            const a=doc.accessors[target.POSITION],s=a.sparse;
            assert(s && !('bufferView' in a) && s.indices.componentType===5125);
            const offset=entry=>bytes.byteOffset+(doc.bufferViews[entry.bufferView].byteOffset??0)+(entry.byteOffset??0);
            const rows=new Uint32Array(bytes.buffer,offset(s.indices),s.count);
            const delta=new Float32Array(bytes.buffer,offset(s.values),3*s.count);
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
                const m=palette[joints[j+k]], weight=weights[j+k];
                if(!weight) continue;
                total+=weight;
                for(let axis=0;axis<3;axis++)v[i+axis]+=weight*(m[axis]*points[i]+m[axis+4]*points[i+1]+m[axis+8]*points[i+2]+m[axis+12]);
            }
            assert(Math.abs(total-1)<1e-5);
            assert(Number.isFinite(v[i]+v[i+1]+v[i+2]));
        }
        return {v,tri:view(p.indices)};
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

function inspect(file) {
    const bytes=readFileSync(file), {doc,posed}=decode(bytes);
    const parts=doc.nodes.filter(n=>n.mesh!==undefined);
    assert.equal(parts[0].extras.fittedEnvelope,true,"Supply an anatomy --overlay GLB.");
    const surface=posed(parts[0]);
    const probes=[[.314159,-.271828],[-.334545,.453984],[.163285,.822418]].map(t=>grid(surface,...t));
    const records=parts.slice(1).map(node=>{
        const {v}=posed(node);
        let outside=0,ambiguous=0,recessed=0;
        for(let i=0;i<v.length;i+=3) {
            const results=probes.map(winding=>winding(v[i],v[i+1],v[i+2]));
            const h=results[0];
            if(results.some(q=>q.winding!==h.winding)){ambiguous++;continue;}
            if(!h.winding){outside++;if(h.bracketed)recessed++;}
            else if(h.winding!==1)ambiguous++;
        }
        return {name:node.name,layer:node.extras.layer,tested:v.length/3,outside,ambiguous,recessed,exposed:outside-recessed};
    });
    const sum=k=>records.reduce((n,r)=>n+r[k],0);
    return {file,sha256:createHash("sha256").update(bytes).digest("hex"),
        method:"GLB skin and three independent oblique ray windings in the first frame",count:records.length,
        tested:sum("tested"),outside:sum("outside"),ambiguous:sum("ambiguous"),
        recessed:sum("recessed"),exposed:sum("exposed"),
        records:records.sort((a,b)=>b.outside-a.outside)};
}
const mode=process.argv[2];
const knees=mode==="--knees"||mode==="--asymmetric";
const thighs=mode==="--thighs"||mode==="--asymmetric";
const pelvis=mode==="--pelvis";
const files=process.argv.slice(knees||thighs||pelvis?3:2);
if(!files.length) throw Error("Supply a GLB with a fitted envelope");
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
for(const file of files) {
    const report=inspect(file);
    console.log(JSON.stringify(report));
    if(expected.size) {
        const missing=new Map(expected);
        for(const r of report.records) {
            const id=r.name.split(" ")[0];
            if(!missing.has(id) || missing.get(id)!==r.layer || !r.tested) process.exitCode=1;
            missing.delete(id);
        }
        if(missing.size || report.outside || report.ambiguous) process.exitCode=1;
    }
}
