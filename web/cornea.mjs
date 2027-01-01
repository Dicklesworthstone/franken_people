// Authoring millimetres, in the eye joint's bind frame. X goes towards
// the subject's left, Y up and Z towards the corneal pole, as in the GLB.
const R=12.10, RISE=1.08, LIMBUS=6.02, CLEAR=5.32;
const FRONT=R+RISE, CHAMBER=3.60, BACK_RADIUS=6.80, THICKNESS=.50;
const CORNEA=1.376, AQUEOUS=1.336, PLANE=FRONT-CHAMBER;
const BACK=FRONT-THICKNESS-BACK_RADIUS;

function smooth(v){
  const t=Math.max(0,Math.min(v,1));
  return t*t*(3-2*t);
}

function bend(ray,normal,index){
  const [x,y,z]=ray,[a,b,c]=normal;
  const k=-(x*a+y*b+z*c);
  const disc=1-index*index*(1-k*k);
  if(disc<0)return null;
  const f=index*k-Math.sqrt(disc);
  return [index*x+f*a,index*y+f*b,index*z+f*c];
}

function unit(x,y,z){
  const n=Math.sqrt(x*x+y*y+z*z);
  return [x/n,y/n,z/n];
}

/** Front profile of ocular.globe up to the transition into the sclera.
 * The active area ends where the Sculta profile starts blending out. */
function dome(r2){
  const z=Math.sqrt(R*R-r2);
  return [z+RISE*(1-r2/(LIMBUS*LIMBUS)),1/z+2*RISE/(LIMBUS*LIMBUS)];
}

/** Refract along a camera ray, first into the cornea and then into the
 * aqueous humour. Return where it meets the virtual iris plane in mm.
 * A ray that misses the posterior cap has no view into the chamber. */
export function irisHit(x,y,ray){
  const r2=x*x+y*y;
  if(!(r2<=CLEAR*CLEAR))return null;
  return trace(x,y,dome(r2),ray);
}

function trace(x,y,[z,k],ray){
  const [a,b,c]=bend(ray,unit(x*k,y*k,1),1/CORNEA);
  const s=x*a+y*b+(z-BACK)*c;
  const d=s*s-x*x-y*y-(z-BACK)**2+BACK_RADIUS**2;
  if(s>=0||d<0)return null;
  const t=-s-Math.sqrt(d);
  const u=x+a*t,v=y+b*t,w=z+c*t;
  if(t<0||w<PLANE)return null;
  const inside=bend([a,b,c],unit(u,v,w-BACK),CORNEA/AQUEOUS);
  if(!inside||inside[2]>=0)return null;
  const q=(PLANE-w)/inside[2];
  return [u+q*inside[0],v+q*inside[1]];
}

// The exported iris map gives the *visible* radius from the front. Invert
// the on-axis ray trace once. Applying another magnification here would
// enlarge the pupil and carry the iris into the vessels on the white.
const STEP=.02;
const frontal=Array.from({length:1+Math.round(CLEAR/STEP)},(_,i)=>irisHit(i*STEP,0,[0,0,-1])[0]);
function apparent(r){
  let lo=0,hi=frontal.length-1;
  while(hi>lo+1){
    const mid=(lo+hi)>>1;
    if(frontal[mid]<r)lo=mid;else hi=mid;
  }
  const t=(r-frontal[lo])/(frontal[hi]-frontal[lo]);
  return (lo+t)*STEP;
}

/** Where the iris is seen through this point of the cornea. Preserve the
 * surface chart on the sclera and ease into it over the peripheral ring. */
export function through(x,y,camera){
  return project(x,y,camera,facing(camera));
}

function facing(camera){
  // An eye chart covers both poles. For views round the back of the
  // head the front cap is hidden. Keep the original posterior pole.
  const axis=camera[2]/Math.hypot(...camera);
  return smooth((axis+.20)/.37);
}

function project(x,y,camera,face){
  const r2=x*x+y*y;
  if(r2>=CLEAR*CLEAR||!face)return [x,y];
  const cap=dome(r2);
  const ray=unit(x-camera[0],y-camera[1],cap[0]-camera[2]);
  const hit=trace(x,y,cap,ray);
  if(!hit)return [x,y];
  const rho=Math.sqrt(hit[0]*hit[0]+hit[1]*hit[1]);
  const scale=rho<1e-8?1:apparent(rho)/rho;
  const t=smooth((CLEAR-Math.sqrt(r2))/1.1)*face;
  const dx=hit[0]*scale-x,dy=hit[1]*scale-y;
  const step=Math.sqrt(dx*dx+dy*dy);
  if(step===0)return [x,y];
  // Limit a large displacement by the distance to the end of its chord.
  // This preserves the surface vessels. Simply fading the displacement
  // can fold the outer iris back on itself when seen from the side.
  const along=(x*dx+y*dy)/step;
  const available=Math.sqrt(CLEAR**2-r2+along**2)-along;
  const u=t*step/available;
  const s=t/Math.pow(1+(u/.70)**6,1/6);
  return [x+s*dx,y+s*dy];
}

export const opticsInfo=Object.freeze({model:"aqueous-v1",chamberMm:CHAMBER,
  posteriorRadiusMm:BACK_RADIUS,corneaMm:THICKNESS,corneaIor:CORNEA,aqueousIor:AQUEOUS,clearRadiusMm:CLEAR,gridMm:.125});

// Keep both the exported bind vertices and their UVs fixed. Each eye gets
// its own dynamic copy of the colour texture. Only rays inside the limbus
// change. The rest of the white and every material property stay put.
function chart(T,mesh){
  const map=mesh.material.map;
  if(!map?.image)throw Error('Missing iris chart');
  const {width:n,height}=map.image;
  if(n!==1024||height!==n||map.format!==T.RGBAFormat||map.type!==T.UnsignedByteType||
      map.colorSpace!==T.SRGBColorSpace||map.flipY)throw Error('Expected the 32 mm sRGB eye chart');
  const ctx=new OffscreenCanvas(n,n).getContext('2d');
  ctx.drawImage(map.image,0,0);
  const source=ctx.getImageData(0,0,n,n).data;
  const data=new Uint8Array(source),texture=chartTexture(T,map,data);
  charts.add(texture);
  mesh.material=mesh.material.clone();
  mesh.material.map=texture;
  return at=>{
    reproject(source,data,at);
    texture.needsUpdate=true;
  };
}

// Interpolate light before encoding as sRGB again. One table for both eyes.
const linear=Float64Array.from({length:256},(_,i)=>{
  const v=i/255;
  return 65535*(v<=.04045?v/12.92:((v+.055)/1.055)**2.4);
});
const srgb=Uint8Array.from({length:65536},(_,i)=>{
  const v=i/65535;
  return Math.round(255*(v<=.0031308?v*12.92:1.055*v**(1/2.4)-.055));
});

/** A separate image for light reflected onto the globe. The bind routine
 * checks the 32 mm chart, its orientation and its rigid joint.
 * Leave flat irises, clay studies and other materials alone. */
const charts=new WeakSet();

function chartTexture(T,map,data){
  const texture=new T.DataTexture(data,map.image.width,map.image.height);
  for(const key of ['channel','wrapS','wrapT','magFilter','minFilter','anisotropy','generateMipmaps',
    'flipY','rotation','matrixAutoUpdate','colorSpace'])texture[key]=map[key];
  for(const key of ['offset','repeat','center','matrix'])texture[key].copy(map[key]);
  return texture;
}

// The corners and films have vertex pigment but no painted maps.
// Give each wet surface its own chart in the resting face plane.
// Assign UVs once at load, before the first deformation upload. The
// incident light can then change without touching any bound attribute.
const margins=new WeakMap();

function bindMargin(T,mesh){
  const m=mesh.material;
  if(!mesh.isSkinnedMesh||!['Lacrimal caruncle','Tear meniscus'].includes(m?.name))return;
  const attrs=mesh.geometry.attributes;
  if(attrs.uv||m.map||m.transparent||!m.vertexColors||!attrs.color)return;
  const p=attrs.position;
  const box=new T.Box3().setFromBufferAttribute(p);
  const centre=box.getCenter(new T.Vector3());
  const size=box.getSize(new T.Vector3());
  const width=Math.max(.004,size.x,size.y)*1.1;
  const uv=new T.BufferAttribute(new Float32Array(p.count*2),2);
  for(let i=0;i<p.count;i++)uv.setXY(i,
    .5+(p.getX(i)-centre.x)/width,.5+(p.getY(i)-centre.y)/width);
  mesh.geometry.setAttribute('uv',uv);
  margins.set(mesh,{uv,radius:m.name==='Tear meniscus'?6:12});
}

export function reflectedChart(T,mesh){
  if(margins.has(mesh)){
    const n=128;
    const data=new Uint8Array(n*n*4).fill(255);
    const map=new T.DataTexture(data,n,n);
    map.colorSpace=T.SRGBColorSpace;
    map.minFilter=map.magFilter=T.LinearFilter;
    map.needsUpdate=true;
    return {...margins.get(mesh),map};
  }
  const page=mesh.material?.map;
  if(!charts.has(page))return;
  return {page,uv:mesh.geometry.attributes.uv,map:chartTexture(T,page,new Uint8Array(page.image.data))};
}

// Only the arriving light varies slowly. Spread it on the chart first,
// then multiply by the full detail of the iris and the fine vessels
// in the white. These samples have already passed the visibility test.
export function illuminateChart({page,map,radius=11},samples){
  const edge=128; // on the globe one cell covers .25 mm
  if(!samples.length){
    const dst=map.image.data;
    for(let i=0;i<dst.length;i+=4)dst[i]=dst[i+1]=dst[i+2]=0;
    map.needsUpdate=true;
    return 0;
  }
  const layer=new Float32Array(4*edge*edge);
  for(const [u,v,r,g,b] of samples){
    const a=u*edge-.5, d=v*edge-.5;
    for(let y=Math.max(0,Math.ceil(d-radius));y<=Math.min(edge-1,d+radius);y++){
      for(let x=Math.max(0,Math.ceil(a-radius));x<=Math.min(edge-1,a+radius);x++){
        const w=Math.max(0,1-((x-a)**2+(y-d)**2)/(radius*radius))**3;
        const i=4*(y*edge+x);
        layer[i]+=r*w;layer[i+1]+=g*w;layer[i+2]+=b*w;layer[i+3]+=w;
      }
    }
  }
  for(let i=0;i<layer.length;i+=4){
    const weight=layer[i+3]||1;
    for(let k=i;k<i+3;k++)layer[k]/=weight;
  }
  // Keep the receiver in the same sRGB texture format and count
  // any channels that would exceed the available range before upload.
  let clipped=0;
  const src=page?.image.data,dst=map.image.data,n=map.image.width;
  for(let y=0;y<n;y++){
    const v=Math.max(0,Math.min(edge-1,(y+.5)*edge/n-.5));
    const q=Math.min(edge-2,v|0),dy=v-q;
    for(let x=0;x<n;x++){
      const u=Math.max(0,Math.min(edge-1,(x+.5)*edge/n-.5));
      const p=Math.min(edge-2,u|0),dx=u-p;
      for(let c=0;c<3;c++){
        const k=4*(q*edge+p)+c,next=k+4*edge;
        const lo=layer[k]+dx*(layer[k+4]-layer[k]);
        const hi=layer[next]+dx*(layer[next+4]-layer[next]);
        const i=4*(y*n+x)+c;
        // Vertex pigmentation of the margins is applied at draw time.
        const value=(src?linear[src[i]]:65535)*(lo+dy*(hi-lo));
        if(value>65535)clipped++;
        dst[i]=srgb[Math.round(Math.min(65535,value))];
      }
    }
  }
  map.needsUpdate=true;
  return clipped;
}

// Trace a regular grid of rays. Interpolate their points on the iris,
// then bilinearly sample the original pigment at each texel. Repeated
// turns therefore cost one resample and cannot blur the eye over time.
export function reproject(src,dst,camera){
  const n=1024,px=32,step=px*opticsInfo.gridMm,mid=(n-1)/2;
  if(src.length!==4*n*n||dst.length!==src.length||src.buffer===dst.buffer||
      camera.length!==3||!camera.every(Number.isFinite)||Math.hypot(...camera)<=FRONT)
    throw Error('Expected distinct eye charts and a camera outside the eye');
  const face=facing(camera);
  const start=n/2-Math.ceil(CLEAR*px/step+1)*step,end=n-start;
  const line=(y,row)=>{
    for(let x=start,i=0;x<=end;x+=step){
      const [u,v]=project((x-mid)/px,(mid-y)/px,camera,face);
      row[i++]=u*px+mid;row[i++]=mid-v*px;
    }
  };
  let a=new Float64Array(((end-start)/step+1)*2),b=a.slice();
  line(start,a);
  for(let y=start;y<end;y+=step){
    line(y+step,b);
    for(let k=0;k<step;k++){
      const s=k/step;
      let u=a[0]+s*(b[0]-a[0]),v=a[1]+s*(b[1]-a[1]);
      let j=((y+k)*n+start)*4;
      for(let i=2;i<a.length;i+=2){
        const nextU=a[i]+s*(b[i]-a[i]),nextV=a[i+1]+s*(b[i+1]-a[i+1]);
        // Only skip cells that stay on the sclera for every view.
        const x=start+(i/2-1)*step;
        if((x-mid)**2+(mid-y)**2>(CLEAR*px+2*step)**2){
          u=nextU;v=nextV;
          j+=4*step;
          continue;
        }
        const du=(nextU-u)/step,dv=(nextV-v)/step;
        for(let l=0;l<step;l++,j+=4,u+=du,v+=dv){
          const p=u|0,q=v|0,r=u-p,t=v-q;
          const srcOffset=4*(q*n+p);
          for(let c=0;c<3;c++){
            const g=srcOffset+c,h=g+4*n;
            const a0=linear[src[g]],a1=linear[src[h]];
            const lo=a0+r*(linear[src[g+4]]-a0);
            const hi=a1+r*(linear[src[h+4]]-a1);
            dst[j+c]=srgb[Math.round(lo+t*(hi-lo))];
          }
        }
        u=nextU;v=nextV;
      }
    }
    [a,b]=[b,a];
  }
}

// The eye is rigidly weighted to one joint. The texture chart is measured
// before the fit. Derive the fitted metres per chart millimetre from the
// two poles, and check the bind frame before touching the attribute.
function bindGlobe(mesh,T){
  const {position,uv,skinIndex,skinWeight}=mesh.geometry.attributes;
  if(!position||!uv||!skinIndex||!skinWeight||!position.count||
      [uv,skinIndex,skinWeight].some(a=>a.count!==position.count))throw Error('Missing eye attributes');
  const joint=skinIndex.getX(0),eye=mesh.skeleton.bones[joint];
  if(!/^eye\.?[LR]$/.test(eye?.name))throw Error('Expected an eye joint');
  const origin=eye.position.clone().set(0,0,0);
  const inverse=mesh.skeleton.boneInverses[joint];
  const point=origin.clone();
  let far=-Infinity,near=Infinity;
  for(let i=0;i<position.count;i++){
    if(skinIndex.getX(i)!==joint||skinWeight.getX(i)!==1)throw Error('Eye is not rigid');
    point.fromBufferAttribute(position,i).applyMatrix4(inverse);
    far=Math.max(far,point.z);
    near=Math.min(near,point.z);
  }
  const metres=(far-near)/(R+FRONT);
  if(!(metres>0&&Math.abs(far/metres-FRONT)<.005))throw Error('Corneal pole does not match the chart');
  let cap=0;
  for(let i=0;i<uv.count;i++){
    point.fromBufferAttribute(position,i).applyMatrix4(inverse).divideScalar(metres);
    const x=32*(uv.getX(i)-.5),y=32*(.5-uv.getY(i));
    if(!(Math.hypot(point.x-x,point.y-y)<.005))throw Error('Eye chart disagrees with its fit');
    if(point.z>0&&x*x+y*y<CLEAR*CLEAR){
      const [z]=dome(x*x+y*y);
      if(!(Math.abs(point.z-z)<.006))throw Error('Cornea does not match the front surface');
      cap++;
    }
  }
  if(!cap)throw Error('Missing corneal surface');
  const local=origin.clone();
  const update=chart(T,mesh);
  let prior;
  const draw=camera=>{
    eye.updateWorldMatrix(true,false);
    eye.worldToLocal(camera.getWorldPosition(local)).divideScalar(metres);
    if(prior&&local.equals(prior))return;
    update(local.toArray());
    prior=local.clone();
  };
  return {side:eye.name.at(-1),draw};
}

export function corneas(model,T,reflected=false){
  const cells=new Map();
  const asset=model.asset;
  if(asset?.generator==='FrankenPeople'&&asset.extras?.irisChart==='frankenpeople.iris/1'){
    model.scene.traverse(mesh=>{
      if(reflected)bindMargin(T,mesh);
      if(mesh.isSkinnedMesh&&mesh.material?.name==='Corneal film and sclera'){
        const {side,draw}=bindGlobe(mesh,T);
        if(cells.has(side))throw Error('Duplicate eye');
        cells.set(side,draw);
      }
    });
  }else return;
  if(cells.size!==2)throw Error('Expected two eyes');
  return camera=>{for(const draw of cells.values())draw(camera);};
}
