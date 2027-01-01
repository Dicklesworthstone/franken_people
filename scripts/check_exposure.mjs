#!/usr/bin/env node
/** Compare the light in the studio's photographs with geometry, on the real FrankenThreeD GPU renderer.
 * node scripts/check_exposure.mjs
 * Install playwright-core under out/vis. Use CHROMIUM_PATH for a different browser.
 */
import assert from 'node:assert/strict';
import {spawn} from 'node:child_process';
import {once} from 'node:events';
import {mkdtemp,writeFile} from 'node:fs/promises';
import {createRequire} from 'node:module';
import {tmpdir} from 'node:os';
import path from 'node:path';
import {fileURLToPath} from 'node:url';

const root=fileURLToPath(new URL('../',import.meta.url));
const {chromium}=createRequire(path.join(root,'out/vis/package.json'))('playwright-core');
// The studio page needs something to serve. The scenes below replace it.
const stub=path.join(await mkdtemp(path.join(tmpdir(),'fp-exposure-')),'stub.obj');
await writeFile(stub,'# coordinates in metres\nv 0 0 0\nv .1 0 0\nv 0 .1 .1\nf 1 2 3\n');
const server=spawn(process.execPath,[path.join(root,'scripts/studio.mjs'),stub],{stdio:['ignore','pipe','inherit']});

/** Runs in the page. Photograph boxes on level ground from straight above and return one row of light. */
async function row({boxes,lamps,sky,count,span,finish,slide,skin,paint,wet,radius=.15,bounce=0,search,lens,focusM,black,room,rough,veil,sheer,stage,sweep}) {
  const T=await import('three/webgpu');
  const {createStudio}=await import('/scene.mjs');
  const {createExposure}=await import('/exposure.mjs');
  const errors=[],size=512;
  const canvas=document.body.appendChild(document.createElement('canvas'));
  const {renderer}=await createStudio(canvas,new URLSearchParams('photo&staging=none'),e=>errors.push(e));
  const scene=new T.Scene();
  scene.background=new T.Color(0);
  const material=skin?new T.MeshPhysicalMaterial({color:0x808080,roughness:1,specularIntensity:0}):finish?new T.MeshStandardMaterial({color:0x808080,roughness:.63}):new T.MeshLambertMaterial({color:0x808080});
  if(paint){
    material.map=new T.DataTexture(new Uint8Array(paint),2,1);
    material.map.colorSpace=T.SRGBColorSpace;
    material.map.needsUpdate=true;
  }
  if(black)material.color.set(0);
  if(Array.isArray(rough)){
    const bytes=rough.map(g=>[83,g,0,255]).flat();
    const map=new T.DataTexture(new Uint8Array(bytes),rough.length,1);
    map.needsUpdate=true;
    material.roughnessMap=material.metalnessMap=map;
    material.roughness=.8;
  }else if(rough!==undefined)material.roughness=rough;
  if(skin==='oily'){
    // Real skin has a map of its roughness.
    Object.assign(material,{roughness:.6,specularIntensity:1,roughnessMap:new T.DataTexture(new Uint8Array([255,255,255,255]),1,1)});
    material.roughnessMap.needsUpdate=true;
  }
  // In a scene of undivided panels the renderer would add reflections of its own.
  const ground=new T.Mesh(new T.PlaneGeometry(2,2,7,7).rotateX(-Math.PI/2),material);
  if(room){
    // Stand inside a ball instead, whose faces and normals all point inwards.
    ground.geometry=new T.SphereGeometry(room,256,128);
    ground.geometry.index.array.reverse();
    ground.geometry.attributes.normal.array.forEach((v,i,a)=>{a[i]=-v;});
  }
  ground.receiveShadow=true;
  scene.add(ground);
  for(const {size:[x,y,z],at,color,hung} of boxes){
    const box=new T[hung?'SkinnedMesh':'Mesh'](new T.BoxGeometry(x,y,z,7,7,7),color===undefined?material:new T.MeshLambertMaterial({color}));
    if(hung){
      // The box hangs on a bone, as every part of a person does.
      const bone=new T.Bone(),n=box.geometry.attributes.position.count;
      box.geometry.setAttribute('skinIndex',new T.BufferAttribute(new Uint16Array(4*n),4));
      box.geometry.setAttribute('skinWeight',new T.BufferAttribute(new Float32Array(4*n).map((_,i)=>i%4?0:1),4));
      box.add(bone);
      box.bind(new T.Skeleton([bone]));
    }
    box.position.set(...at);
    box.castShadow=box.receiveShadow=true;
    scene.add(box);
  }
  if(veil){
    // A sheet between camera and ground that shows only from below, like the near wall of the studio.
    const sheet=new T.Mesh(new T.PlaneGeometry(.2,.2,7,7).rotateX(Math.PI/2),new T.MeshLambertMaterial({color:0x808080}));
    sheet.position.y=.5;
    scene.add(sheet);
  }
  if(sheer){
    // A see-through ball around everything, like the skin over a skeleton.
    scene.add(new T.Mesh(new T.SphereGeometry(.45,64,32),
      new T.MeshLambertMaterial({color:0,transparent:true,opacity:.1,depthWrite:false})));
  }
  let ball,oil;
  if(wet){
    ball=new T.Mesh(new T.SphereGeometry(.01,128,64),
      new T.MeshPhysicalMaterial({color:0,roughness:.19,clearcoat:.31,clearcoatRoughness:.15}));
    if(wet==='mapped'){
      oil=new T.DataTexture(new Uint8Array([11,255,0,255]),1,1);
      oil.needsUpdate=true;
      ball.material.roughnessMap=ball.material.metalnessMap=oil;
    }
    ball.position.y=.01;
    scene.add(ball);
  }
  // A black sheet on the ground whose edge slides across the middle while the shutter is open.
  const sheet=slide!==undefined&&new T.Mesh(new T.BoxGeometry(.2,.0002,.2),new T.MeshBasicMaterial({color:0}));
  if(sheet)scene.add(sheet);
  // Plant the old fault after the lamp has been set, right before each draw.
  const pose=sheet?s=>{sheet.position.set((s-.5)*slide-.1,.0001,0);return 1;}:
    wet==='dots'?()=>{ball.material.roughness=.19;ball.material.clearcoatRoughness=.15;return 1;}:undefined;
  const camera=new T.PerspectiveCamera(2*Math.atan(span/2)*180/Math.PI,1,.05,3);
  camera.position.set(0,1,0);
  camera.up.set(0,0,-1);
  camera.lookAt(0,0,0);
  camera.updateMatrixWorld();
  const {photograph,read,resize,bare}=await createExposure(renderer,canvas);
  resize(size,size);
  if(finish==='bare'||skin||wet)bare(scene);
  const setup={scene,camera,aim:new T.Vector3(),radius,reach:1.5,stage,sweep,lamps,sky,count,pose,bounce,search,lens,focusM,
    skins:skin==='spread'?[material]:[]};
  const source=material.roughnessMap;
  const restored=()=>{
    if(material.roughnessMap!==source||material.metalnessMap!==source||material.roughness!==.8||
        rough.some((r,i)=>source.image.data[4*i+1]!==r))throw Error('Changed the packed material');
  };
  const taken=await photograph(setup);
  const light=await read();
  if(Array.isArray(rough)){
    restored();
    const stop=Error('interrupted exposure');
    try{
      await photograph({...setup,pose:()=>{
        const m=material.roughnessMap;
        if(m===source||m!==material.metalnessMap||m.image.data[0]!==83||m.image.data[2]!==0)
          throw Error('Lost a channel of the packed material');
        throw stop;
      }});
      throw Error('Interrupted exposure completed');
    }catch(e){if(e!==stop)throw e;}
    restored();
  }
  if(ball&&(ball.material.roughness!==.19||ball.material.clearcoatRoughness!==.15||
     oil&&(ball.material.roughnessMap!==oil||ball.material.metalnessMap!==oil||oil.image.data[1]!==255)))
    throw Error('The photograph changed the surface of the wet ball');
  if(errors.length)throw Error(errors.join('\n'));
  const [red,green,blue]=[0,1,2].map(c=>Array.from({length:size},(_,i)=>light[4*(size/2*size+i)+c]));
  return {taken,timed:renderer._device.features.has('timestamp-query'),albedo:material.color.g,light:green,red,blue};
}

/** Runs in the page. How much light one hair sends to the eye, summed over lamps in every direction, for eyes at some slants
 * along the hair, and where the streak of black hair is brightest. This runs the code that photographs use. */
async function hair({slants,sigma,deep=1,stray=0}) {
  const T=await import('three/webgpu');
  const {createStudio}=await import('/scene.mjs');
  const {HAIR,lobes}=await import('/fibre.mjs');
  const {renderer}=await createStudio(document.body.appendChild(document.createElement('canvas')),new URLSearchParams('photo&staging=none'),()=>{});
  const device=renderer.backend.device,[M,N]=[1024,256];
  const code=/* wgsl */`${lobes}
    @group(0) @binding(0) var<storage,read> slant: array<f32>;
    @group(0) @binding(1) var<storage,read_write> out: array<vec4f>;
    @compute @workgroup_size(64) fn sum(@builtin(global_invocation_id) id: vec3u) {
      let m=${M}u;
      let so=slant[id.y];
      let to=(f32(id.x)+0.5)/f32(m)*PI-PI/2.0;
      var all=vec3f(0.0);
      for (var k=0;k<${N};k++) {
        let phi=(f32(k)+0.5)/${N}.0*2.0*PI;
        all+=fibre(vec3f(1.0,0.0,0.0),vec3f(sin(so),cos(so),0.0),vec3f(sin(to),cos(to)*cos(phi),cos(to)*sin(phi)),
          vec3f(${sigma.join()}),${HAIR.eta},${HAIR.tilt},${HAIR.along**2+stray**2},${.1+.15*HAIR.around},vec3f(1.0),f32(${deep}),f32(${stray}));
      }
      out[id.y*m+id.x]=vec4f(all*cos(to)*(PI/f32(m))*(2.0*PI/${N}.0),to);
    }`;
  const pipeline=device.createComputePipeline({layout:'auto',compute:{entryPoint:'sum',module:device.createShaderModule({code})}});
  const usage=GPUBufferUsage,given=device.createBuffer({size:4*slants.length,usage:usage.STORAGE|usage.COPY_DST});
  const size=16*M*slants.length,out=device.createBuffer({size,usage:usage.STORAGE|usage.COPY_SRC}),copy=device.createBuffer({size,usage:usage.MAP_READ|usage.COPY_DST});
  device.queue.writeBuffer(given,0,new Float32Array(slants.map(d=>d*Math.PI/180)));
  const encoder=device.createCommandEncoder(),pass=encoder.beginComputePass();
  pass.setPipeline(pipeline);
  pass.setBindGroup(0,device.createBindGroup({layout:pipeline.getBindGroupLayout(0),entries:[given,out].map((buffer,binding)=>({binding,resource:{buffer}}))}));
  pass.dispatchWorkgroups(M/64,slants.length);
  pass.end();
  encoder.copyBufferToBuffer(out,0,copy,0,size);
  device.queue.submit([encoder.finish()]);
  await copy.mapAsync(GPUMapMode.READ);
  const light=new Float32Array(copy.getMappedRange());
  return slants.map((_,i)=>{
    const row=Array.from({length:M},(_,j)=>light.slice(4*(i*M+j),4*(i*M+j)+4));
    const best=row.reduce((a,b)=>a[0]/Math.cos(a[3])>b[0]/Math.cos(b[3])?a:b);
    return {sum:[0,1,2].map(c=>row.reduce((s,v)=>s+v[c],0)),brightest:best[3]*180/Math.PI};
  });
}

/** Runs in the page. Photograph a mat of black hairs that lie along x, from straight above, with a small lamp at \`at\`.
 * Returns one row of light. A mat of `paper` is plain white instead. With `swing` the mat hangs on two joints, and its right
 * end has turned by so many degrees. A `bar` 8 mm thick lies across it, to the right of the middle and 1 mm above. */
async function mat({at,span,turned=false,paper=false,colour=[1e-4,1e-4,1e-4],count=64,swing=0,bar=false}) {
  const T=await import('three/webgpu');
  const {createStudio}=await import('/scene.mjs');
  const {createExposure}=await import('/exposure.mjs');
  const errors=[],size=256;
  const canvas=document.body.appendChild(document.createElement('canvas'));
  const {renderer}=await createStudio(canvas,new URLSearchParams('photo&staging=none'),e=>errors.push(e));
  const scene=new T.Scene();
  scene.background=new T.Color(0);
  const hairs=80,steps=16,wide=.0011,long=1.2*span,position=[],normal=[],color=[],index=[];
  for(let h=0;h<hairs;h++)for(let k=0;k<=steps;k++)for(const side of [0,1]){
    const n=position.length/3;
    // The ends of a hair name its root and its tip. Neighbours overlap a little.
    position.push((turned?-1:1)*(k/steps-.5)*long,1e-5*(h%2),(h-hairs/2+(side?1.05:-.05))*wide);
    normal.push(0,1,0);
    color.push(...colour);
    if(k<steps&&side===0)index.push(n,n+1,n+2,n+2,n+1,n+3);
  }
  const geometry=new T.BufferGeometry();
  for(const [key,value] of Object.entries({position,normal,color}))geometry.setAttribute(key,new T.BufferAttribute(new Float32Array(value),3));
  geometry.setIndex(index);
  const material=paper?new T.MeshLambertMaterial({side:T.DoubleSide}):new T.MeshStandardMaterial({name:'Hair',vertexColors:true,side:T.DoubleSide,roughness:.44});
  const mesh=new (swing?T.SkinnedMesh:T.Mesh)(paper?new T.PlaneGeometry(2,2,7,7).rotateX(-Math.PI/2):geometry,material);
  mesh.castShadow=mesh.receiveShadow=true;
  scene.add(mesh);
  if(swing){
    const joints=[new T.Bone(),new T.Bone()],share=position.filter((_,i)=>i%3===0).map(x=>x/long+.5);
    geometry.setAttribute('skinIndex',new T.BufferAttribute(new Uint16Array(share.flatMap(()=>[0,1,0,0])),4));
    geometry.setAttribute('skinWeight',new T.BufferAttribute(new Float32Array(share.flatMap(s=>[1-s,s,0,0])),4));
    mesh.add(...joints);
    mesh.bind(new T.Skeleton(joints));
    joints[1].rotation.z=swing*Math.PI/180;
  }
  if(bar){
    // Round, because the renderer lights scenes with flat panels as rooms, without the shadow map that people get.
    const above=new T.Mesh(new T.CylinderGeometry(.004,.004,.1,32).rotateX(Math.PI/2),new T.MeshStandardMaterial({color:0,roughness:1}));
    above.position.set(.004,.005,0);
    above.castShadow=true;
    scene.add(above);
  }
  const camera=new T.PerspectiveCamera(2*Math.atan(span/2)*180/Math.PI,1,.05,3);
  camera.position.set(0,1,0);
  camera.up.set(0,0,-1);
  camera.lookAt(0,0,0);
  camera.updateMatrixWorld();
  const {photograph,read,resize}=await createExposure(renderer,canvas);
  resize(size,size);
  // The studio shows a person before it takes the photograph. FrankenThreeD draws a mesh with joints by its own shaders,
  // the ones that people get, only if it has seen it in such a material first.
  if(swing)await renderer.renderAsync(scene,camera);
  await photograph({scene,camera,aim:new T.Vector3(),radius:.3,reach:2,lamps:[{at,half:[.01,.01],round:true,lux:1,color:0xffffff}],
    sky:{lux:0,above:0xffffff,below:0xffffff},count,bounce:0,skins:[]});
  const light=await read();
  if(errors.length)throw Error(errors.join('\n'));
  if(mesh.material!==material)throw Error('The photograph kept the hair in other clothes');
  return Array.from({length:size},(_,i)=>{
    let v=0;
    for(let j=size/2-32;j<size/2+32;j++)v+=light[4*(j*size+i)+1]/64;
    return v;
  });
}

/** Runs in the page. Photograph a sheet or a ball of skin from straight above, with a small lamp at `at`.
 * Returns one row of red light, and what the renderer sends through skin without any depth. */
async function backlit({shape,at,glow,span,thick=.0018,polished=false}) {
  const T=await import('three/webgpu');
  const {createStudio}=await import('/scene.mjs');
  const {createExposure}=await import('/exposure.mjs');
  const {evaluateSssActivation}=await import('/ingest/gpu_penner_sss.mjs');
  const errors=[],size=256;
  const canvas=document.body.appendChild(document.createElement('canvas'));
  const {renderer}=await createStudio(canvas,new URLSearchParams('photo&staging=none'),e=>errors.push(e));
  const scene=new T.Scene();
  scene.background=new T.Color(0);
  const material=new T.MeshPhysicalMaterial({color:0x808080,roughness:1,specularIntensity:0,thickness:.1,attenuationDistance:thick});
  if(polished){
    material.roughness=.31;
    material.specularIntensity=1;
  }
  material.attenuationColor.setRGB(glow,0,0);
  material.shadowSide=T.FrontSide;
  const skin=new T.Mesh(shape.ball?new T.SphereGeometry(shape.ball,256,128):new T.BoxGeometry(.06,shape.sheet,.06,7,7,7),material);
  skin.castShadow=skin.receiveShadow=true;
  scene.add(skin);
  const camera=new T.PerspectiveCamera(2*Math.atan(span/2)*180/Math.PI,1,.05,3);
  camera.position.set(0,1,0);
  camera.up.set(0,0,-1);
  camera.lookAt(0,0,0);
  camera.updateMatrixWorld();
  const {photograph,read,resize,bare}=await createExposure(renderer,canvas);
  resize(size,size);
  bare(scene);
  await photograph({scene,camera,aim:new T.Vector3(),radius:.05,lamps:[{at,half:[5e-4,5e-4],lux:1,color:0xffffff}],
    sky:{lux:0,above:0,below:0},count:16,skins:[material]});
  const light=await read();
  if(errors.length)throw Error(errors.join('\n'));
  if(Math.abs(material.attenuationColor.r-glow)>1e-9)throw Error('The photograph changed what skin lets through');
  return {red:Array.from({length:size},(_,i)=>light[4*(size/2*size+i)]),
    minimum:light.reduce((low,v)=>Math.min(low,v),0),
    strength:evaluateSssActivation(material,'studio').backlitStrength};
}

const results=[];
function record(name,measured,expected,limit) {
  results.push({name,measured:+measured.toPrecision(4),expected:+expected.toPrecision(4),limit,
    ok:Math.abs(measured-expected)<=limit});
}

let browser;
try {
  const [line]=await once(server.stdout,'data');
  browser=await chromium.launch({executablePath:process.env.CHROMIUM_PATH??'/Applications/Google Chrome.app/Contents/MacOS/Google Chrome',
    headless:true,args:['--enable-unsafe-webgpu','--enable-features=WebGPU','--no-first-run']});
  const page=await browser.newPage({viewport:{width:640,height:640}});
  page.on('pageerror',e=>console.error(e.message));
  await page.goto(String(line).trim());
  await page.waitForFunction(()=>window.study||window.studyError,null,{timeout:60000});
  const adapter=await page.evaluate(()=>{
    if(window.studyError)throw Error(window.studyError);
    return window.study.first.adapter;
  });
  const dark={lux:0,above:0xffffff,below:0xffffff},lamp={at:[0,1,1e-4],half:[.15,.15],round:true,lux:1,color:0xffffff};
  const centre=l=>l.slice(252,260).reduce((a,b)=>a+b)/8;

  // A low view used to see over the studio wall behind an outstretched hand.
  // Follow a walk too, including a camera outside looking through the ceiling.
  const field=await page.evaluate(async()=>{
    const T=await import('three/webgpu'),{stage,stageDepth}=await import('/scene.mjs');
    let count=0,holes=0;
    for(const path of [new T.Vector3(),new T.Vector3(3,0,4)]){
      const height=1.68,centre=new T.Vector3(.24,1.3,-.3),floor=.02;
      const wall=stage(new T.Scene(),centre,floor,height,path,0);
      if(!wall.receiveShadow||wall.castShadow)throw Error('stage changed shadow roles');
      for(const at of [0,.5,1]){
        const palm=centre.clone().addScaledVector(path,at);
        palm.x+=.41;
        for(const elevation of [42,55,60,75,89,90]){
          const a=elevation*Math.PI/180;
          for(let i=0;i<16;i++){
            const u=2*Math.PI*i/16;
            const up=new T.Vector3(Math.sin(u)*Math.cos(a),Math.sin(a),Math.cos(u)*Math.cos(a));
            const hit=new T.Raycaster(palm,up).intersectObject(wall)[0];
            count++;
            if(!hit||hit.face.normal.dot(up)>=0)holes++;
          }
        }
        const above=palm.clone();
        above.y+=4*height;
        const ground=new T.Raycaster(above,new T.Vector3(0,-1,0)).intersectObject(wall)[0];
        if(!ground||Math.abs(ground.point.y-floor)>1e-6)throw Error('near side obscures the walk');
      }
    }
    // Body view at 1.32 s. At this angle the end of the wall curves
    // past its depth on a 5 by 5 grid. The visual pipeline treats
    // everything in the last 0.5% of camera depth as sky.
    const h=1.756,path=new T.Vector3(.027,0,3.176),centre=new T.Vector3(0,h/2,0);
    const wall=stage(new T.Scene(),centre,0,h,path,0);
    const camera=new T.PerspectiveCamera(26,1280/860,.1,20);
    const aim=centre.clone().addScaledVector(path,1.32/2.5);
    camera.position.setFromSphericalCoords(1.13*1.09*h*.5/Math.tan(13*Math.PI/180),
      86*Math.PI/180,25*Math.PI/180).add(aim);
    camera.lookAt(aim);
    camera.updateMatrixWorld();
    const sample=(x,y)=>{
      const ray=new T.Raycaster();
      ray.setFromCamera(new T.Vector2(x,y),camera);
      const {point}=ray.intersectObject(wall)[0];
      return -point.applyMatrix4(camera.matrixWorldInverse).z;
    };
    let sparse=0;
    for(let i=-2;i<=2;i++)for(let j=-2;j<=2;j++)sparse=Math.max(sparse,sample(i/2,j/2));
    const patch=sample(805/640-1,1-416/430),depth=stageDepth(wall,camera);
    // Exact maximum at a viewport corner with no vertex in the frame.
    // Depth on this triangle is 2+(x+y)/4. At right and top x=y=depth.
    const face=new T.BufferGeometry();
    face.setAttribute('position',new T.Float32BufferAttribute([-10,-10,3,25,-10,-5.75,-10,25,-5.75],3));
    face.setIndex([0,1,2]);
    const corner=stageDepth(new T.Mesh(face),new T.PerspectiveCamera(90,1,.1,3));
    return {count,holes,patch,sparse,depth,corner};
  });
  assert.equal(field.count,576);
  assert(field.patch>.995*1.02*field.sparse,'sparse control did not reproduce the sky patch');
  record('wall beyond the fitted depth, metres',Math.max(0,field.patch-field.depth),0,1e-8);
  record('wall clipped at a viewport corner, metres',field.corner,4,1e-8);
  record('rays above the subject missing the backdrop',field.holes,0,0);

  // A folded sheet with more than one level of boxes, an equal-distance
  // tie and a nearer flap at the end of the index. Trace from both sides.
  const traced=await page.evaluate(async()=>{
    const T=await import('three/webgpu'),{createTracer}=await import('/bounce.mjs');
    const grid=33*17,points=[],colors=[];
    for(let i=0;i<grid+2;i++){
      const k=i%grid,x=k%33/32,y=Math.floor(k/33)/32,z=i===grid+1 ? .25 : 0;
      points.push(x,y,z, x+1/64,y,z, x,y+1/64,z);
      colors.push(...(i<grid?[1,0,0,0,1,0,0,0,1]:Array(9).fill(1)));
    }
    return [false,true].map(indexed=>{
      const sheet=new T.BufferGeometry();
      sheet.setAttribute('position',new T.Float32BufferAttribute(points,3));
      sheet.setAttribute('color',new T.Float32BufferAttribute(colors,3));
      if(indexed)sheet.setIndex(Array.from({length:points.length/3},(_,i)=>3*(grid+1-Math.floor(i/3))+i%3));
      const mesh=new T.Mesh(sheet,new T.MeshStandardMaterial({vertexColors:true,side:indexed?T.DoubleSide:T.FrontSide}));
      mesh.receiveShadow=true;
      mesh.position.x=-.5;
      const scene=new T.Scene();
      scene.add(mesh);
      const cast=createTracer(scene),v=(...xyz)=>new T.Vector3(...xyz);
      let seen=0;
      for(let k=0;k<grid;k++){
        const x=k%33/32-.5,y=Math.floor(k/33)/32,o=v(x+1/256,y+1/128,1);
        const hit=cast(o,v(0,-0,-1)),back=cast(v(o.x,o.y,-1),v(0,0,1));
        const white=k===1||indexed&&k===0;
        if(hit?.distance!==(k===1 ? .75 : 1)||hit.share.join()!==(white?'1,1,1':'0.25,0.25,0.5')||
           hit.normal.z!==1||cast(v(x+1/64,y+1/64,1),v(0,0,-1))||
           (indexed?back?.distance!==1||back.normal.z!==-1:back!==null))throw Error('wrong first face at '+k);
        seen++;
      }
      return seen;
    });
  });
  assert.deepEqual(traced,[561,561]);

  // A small receiver looking at the inside of a lit sheet. The
  // camera looks through the back face. A second sheet with the other
  // winding hides the receiver from the camera, as a closing lid does.
  const indirect=await page.evaluate(async()=>{
    const T=await import('three/webgpu');
    const {createTracer,eyeSamples}=await import('/bounce.mjs');
    const {illuminateChart}=await import('/cornea.mjs');
    const {spread}=await import('/exposure.mjs');
    const scene=new T.Scene(),camera=new T.PerspectiveCamera();
    camera.position.z=1;
    camera.updateMatrixWorld();
    const mesh=new T.Mesh(new T.PlaneGeometry(.01,.01),new T.MeshStandardMaterial());
    mesh.receiveShadow=true;
    const wall=new T.Mesh(new T.PlaneGeometry(2,2),new T.MeshStandardMaterial());
    wall.receiveShadow=true;
    wall.position.z=.003;
    wall.rotation.x=Math.PI;
    scene.add(mesh,wall);
    const uv=mesh.geometry.attributes.uv;
    uv.setXY(0,.5,.5);
    const site={uv},cells=new Map([[mesh,site]]);
    const read=()=>{
      const cast=createTracer(scene,cells);
      return eyeSamples(site,camera,cast,spread(5),96,(hit,x,y,r,sum)=>{
        if(hit.normal.z>-.999)throw Error('light from the wrong side');
        for(let c=0;c<3;c++)sum[c]+=hit.share[c]*[.5,.25,.125][c];
      });
    };
    const lit=read();
    wall.rotation.x=0;
    const covered=read();
    wall.rotation.x=Math.PI;
    // Keep the receiver until the *entire* chart leaves the guard
    // plane. Turning off shadow reception must not reuse its last pose.
    const guard=2*Math.tan(camera.fov*Math.PI/360);
    camera.position.x=guard+.001;
    camera.updateMatrixWorld();
    const edge=read();
    camera.position.x=guard+.1;
    camera.updateMatrixWorld();
    const outside=read();
    camera.position.x=0;
    camera.updateMatrixWorld();
    mesh.receiveShadow=false;
    const missing=read();
    mesh.receiveShadow=true;
    const restored=read();
    const data=new Uint8Array(4*128*128),pixel=4*(64*128+64);
    data.set([128,64,255,255],pixel);
    const page=new T.DataTexture(data,128,128);
    const map=new T.DataTexture(data.slice(),128,128);
    const paint=samples=>{
      illuminateChart({page,map},samples);
      return Array.from(map.image.data.slice(pixel,pixel+4));
    };
    // The wet corners have their colour on the vertices. Their maps
    // must carry light alone. A covered corner must forget all of it.
    const rim=new T.DataTexture(new Uint8Array(data.length).fill(255),128,128);
    const readRim=samples=>{
      illuminateChart({map:rim,radius:6},samples);
      const texels=rim.image.data;
      return [pixel,pixel+4*6].map(i=>Array.from(texels.slice(i,i+4)));
    };
    const phases=[readRim(lit),readRim(covered),readRim(restored)];
    const clipped=illuminateChart({page,map},[[.5,.5,7,7,7]]);
    return {lit,covered,edge,outside,missing,restored,clipped,phases,first:paint(lit),dark:paint(covered),again:paint(lit),
      original:Array.from(data.slice(pixel,pixel+4))};
  });
  assert.deepEqual(indirect.lit,[[.5,.5,.5,.25,.125]]);
  assert.deepEqual(indirect.edge,indirect.lit);
  assert.deepEqual(indirect.outside,[]);
  assert.deepEqual(indirect.missing,[]);
  assert.deepEqual(indirect.restored,indirect.lit);
  assert.equal(indirect.clipped,2);
  assert.deepEqual(indirect.covered,[]);
  assert.deepEqual(indirect.first,[92,30,99,255]);
  assert.deepEqual(indirect.dark,[0,0,0,255]);
  assert.deepEqual(indirect.again,indirect.first);
  assert.deepEqual(indirect.original,[128,64,255,255]);
  const blank=[0,0,0,255];
  assert.deepEqual(indirect.phases[0],[[188,137,99,255],blank]);
  assert.deepEqual(indirect.phases[1],[blank,blank]);
  assert.deepEqual(indirect.phases[2],indirect.phases[0]);

  // Two independently lit patches. Importance selection leaves three
  // lamps on one and only one on the other. The retained patches are
  // wide enough to cap the irradiance even at this 12 mm distance.
  const bounce=await page.evaluate(async()=>{
    const T=await import('three/webgpu');
    const {createTracer,choose}=await import('/bounce.mjs');
    const {receivers}=await import('/exposure.mjs');
    const plane=new T.Mesh(new T.PlaneGeometry(2,2),new T.MeshStandardMaterial());
    plane.receiveShadow=true;
    const cast=createTracer(plane);
    const camera=new T.PerspectiveCamera(40,1,.01,4);
    camera.position.z=1;
    camera.updateMatrixWorld();
    const sample=()=>receivers(camera,cast).map(hit=>hit.point);
    const nominal=sample();
    camera.setViewOffset(704,704,37,-18,705,706);
    const shifted=sample();
    const sides=[-.02,.02];
    const lamps=[.01,.02,.03,.99,.01,.99,.99,.99].map((keep,i)=>({
      at:{x:sides[i>>2],y:0,z:.012},normal:{x:0,y:0,z:-1},color:[1,.5,.1],
      beam:[.8,.9],halfWidth:.01,limit:.01,keep
    }));
    const seen=Array.from({length:128},(_,i)=>({
      point:{x:sides[i%2],y:0,z:0},normal:{x:0,y:0,z:1}
    }));
    const sparse=choose(lamps,seen,4),full=choose(lamps,seen,8);
    const wide=choose(lamps.map(l=>({...l,footprint:.017})),seen,4);
    return {wide,samples:nominal.length,shift:Math.max(...nominal.map((p,i)=>p.distanceTo(shifted[i]))),
      sparse,full,empty:choose([],seen,4),dark:choose(lamps,[],4)};
  });
  assert.equal(bounce.samples,2048);
  record('reflected receivers after lens offset, m',bounce.shift,0,1e-12);
  assert.deepEqual(bounce.sparse.map(p=>p.index),[0,1,2,4]);
  assert(bounce.full.length===8&&bounce.full.every(p=>p.odds===1&&p.tint.every(c=>c===1)));
  assert.deepEqual(bounce.empty,[]);
  assert(bounce.dark.every(p=>p.tint.every(c=>c===1)));
  for(let c=0;c<3;c++){
    const light=[0,0];
    for(const {index,odds,tint} of bounce.sparse){
      const radius=Math.max(.012,.01/Math.sqrt(odds));
      light[index>>2]+=tint[c]/odds*(.012/radius)**2/4;
    }
    record('mean power on the two patches, channel '+c,(light[0]+light[1])/2,1,1e-10);
    record('local error on the two patches, channel '+c,Math.max(...light.map(x=>Math.abs(1-x))),0,.1);
  }

  // The retained lamps can cover more ground than the original ray hits.
  // The larger near limit affects the fit and the draw, but must not
  // bias which candidates were selected from the original trace.
  assert.deepEqual(bounce.wide.map(p=>[p.index,p.odds]),bounce.sparse.map(p=>[p.index,p.odds]));
  for(let c=0;c<3;c++){
    let sum=0;
    for(const {odds,tint} of bounce.wide)sum+=tint[c]/odds*(.012/.017)**2/8;
    record('mean power with wider patches, channel '+c,sum,1,1e-10);
  }

  // The shadow pass crops wide cones. Use the same angular falloff
  // when deciding which reflected lamps can illuminate a receiver.
  const trials=await page.evaluate(async()=>{
    const {projectedCone,choose}=await import('/bounce.mjs');
    const {proposals}=await import('/exposure.mjs');
    const seen=[{point:{x:0,y:0,z:1},normal:{x:0,y:0,z:-1}}];
    function odds(cosines,beam){
      const places=cosines.map(z=>({at:{x:0,y:0,z:0},normal:{x:Math.sqrt(1-z*z),y:0,z},
        color:[1,1,1],limit:.01,keep:0,beam}));
      return choose(places,seen,1).map(k=>k.odds);
    }
    return {wide:projectedCone(0),narrow:projectedCone(1),
      cropped:odds([.03,.7],projectedCone(0)),faded:odds([.6,.8],[.5,.9]),
      matte:odds([.25,.75]),rays:[proposals(32,.02,.3),proposals(32,.3,.3),proposals(512,.02,.3)]};
  });
  record('widest projected cone',trials.wide[0],Math.cos(1.5),1e-12);
  assert.equal(trials.wide[0],trials.wide[1]);
  record('narrowest projected cone',trials.narrow[0],Math.cos(.02),1e-12);
  assert.equal(trials.narrow[1],1);
  assert.deepEqual(trials.rays,[96,12,12]);
  // One fifth of the weight still goes by total power alone. A missed
  // cone gets .1 of the pair. Smoothstep at a quarter is .15625.
  for(const [name,expected] of [['cropped',.1],['faded',.225],['matte',.3]]){
    const [a,b]=trials[name];
    record('first lamp share, '+name,a,expected,1e-9);
    record('total lamp share, '+name,a+b,1,1e-9);
  }

  // The very wide reflection from a point on an ear once drew a bright
  // diagonal on the temple. Test the hard edge of the raw projection
  // above, then check the solid angle of every softened cone below.
  const reflection=await page.evaluate(async()=>{
    const {cone,reflectedCone}=await import('/bounce.mjs');
    const {reflectionRays}=await import('/exposure.mjs');
    let width=1,drift=0,power=0;
    const n=16384;
    for(let i=0;i<=n;i++){
      const t=i/n,[a,b]=cone(t),{beam:[outer,inner],gain}=reflectedCone(t);
      if(!(outer>=Math.cos(1.5)&&inner<=1&&inner>outer&&gain>=0&&Number.isFinite(gain)))throw Error('bad beam at '+t);
      const sent=gain*(2-outer-inner);
      width=Math.min(width,inner-outer);
      drift=Math.max(drift,Math.abs(sent-(2-a-b)));
      power+=sent*(i===0||i===n ? .5 : 1);
    }
    // Directions at two adjacent pixels on a fitted head with a softbox.
    const {beam:[outer,inner],gain}=reflectedCone(.041408671516165896);
    const at=c=>{const x=Math.min(1,Math.max(0,(c-outer)/(inner-outer)));return gain*x*x*(3-2*x);};
    return {width,drift,power:power/n,step:at(.087)-at(.048),
      rays:[reflectionRays(20,.28,.3),reflectionRays(32,.02,.3),reflectionRays(512,.29,.3),reflectionRays(20,.28,.3,1)]};
  });
  assert(reflection.width>0);
  record('error in reflected solid angle per lamp in units of pi',reflection.drift,0,1e-12);
  record('mean reflected solid angle in units of pi',reflection.power,1,1e-5);
  record('change across grazing incidence',reflection.step,0,.1);
  assert.deepEqual(reflection.rays,[4096,3072,6144,20]);

  // The last visible skin sample under an occluder should get the same
  // diffuse light as a surface continuing with its colour and irradiance.
  // The other side has a gradient, so dropping taps would bias this edge.
  const edge=await page.evaluate(async()=>{
    const {createStudio}=await import('/scene.mjs');
    const {createSkin}=await import('/skin.mjs');
    const canvas=document.body.appendChild(document.createElement('canvas'));
    const {renderer}=await createStudio(canvas,new URLSearchParams('photo&staging=none'),()=>{});
    const device=renderer.backend.device,spread=createSkin(device),usage=GPUBufferUsage;
    const width=65,height=17,size=width*height*16;
    async function sample(hidden){
      const values=new Float32Array(width*height*4);
      function input(at){
        for(let i=0;i<width*height;i++)values.set(at(i%width-32),4*i);
        const buffer=device.createBuffer({size,usage:usage.STORAGE|usage.COPY_DST|usage.COPY_SRC});
        device.queue.writeBuffer(buffer,0,values);
        return buffer;
      }
      const place=input(x=>hidden&&x<0?[0,0,0,0]:[1,.5,0,0]);
      const colour=input(()=>[1,1,1,0]),shine=input(()=>[.04,.03,.02,0]);
      const light=input(x=>{
        const value=.2+.04*Math.max(x,0);
        return hidden&&x<0?[1,0,1,0]:[value+.04,value+.03,value+.02,0];
      });
      spread({light,colour,shine,place,width,height,pitch:.00008,near:.75,far:1.25});
      const copy=device.createBuffer({size,usage:usage.COPY_DST|usage.MAP_READ});
      const encoder=device.createCommandEncoder();
      encoder.copyBufferToBuffer(light,0,copy,0,size);
      device.queue.submit([encoder.finish()]);
      await copy.mapAsync(GPUMapMode.READ);
      const at=4*(width*8+32),out=Array.from(new Float32Array(copy.getMappedRange()).slice(at-4,at+3));
      for(const buffer of [light,colour,shine,place,copy])buffer.destroy();
      return out;
    }
    return {visible:await sample(true),continued:await sample(false)};
  });
  assert.deepEqual(edge.visible.slice(0,3),[1,0,1]);
  assert(edge.continued[4]>.24,'skin gradient did not spread');
  for(let i=4;i<7;i++)record('diffuse edge channel '+(i-4),edge.visible[i],edge.continued[i],1e-6);

  // A uniform unit sky gives unit illuminance to a matte patch whatever
  // its tilt. Check oblique and vertical receivers as well as level ones.
  const skies=await page.evaluate(async()=>{
    const {skyPoint,spread}=await import('/exposure.mjs');
    const shutter=spread(1);
    return [8,23,32,41,128].map(n=>Array.from({length:n},(_,j)=>[...skyPoint(j,n),...shutter(j)]));
  });
  for(const points of skies){
    const n=points.length;
    const bands=points.map(([,v])=>v).sort((a,b)=>a-b);
    assert.deepEqual(bands,Array.from({length:n},(_,i)=>(i+.5)/n));
    const rays=points.map(([u,v])=>{
      const y=1-2*v,r=Math.sqrt(1-y*y),a=2*Math.PI*u;
      return [r*Math.cos(a),y,r*Math.sin(a)];
    });
    if(n<32)continue;
    let worst=0;
    for(let i=0;i<24;i++)for(let k=0;k<=16;k++){
      const azimuth=i*Math.PI/12,slope=k*Math.PI/16;
      const x=Math.sin(slope)*Math.cos(azimuth),z=Math.sin(slope)*Math.sin(azimuth),y=Math.cos(slope);
      const light=rays.reduce((sum,[a,b,c])=>sum+Math.max(0,x*a+y*b+z*c),0)*4/n;
      worst=Math.max(worst,Math.abs(light-1));
    }
    record('worst tilted sky error with '+n+' rays',worst,0,1.5/n);
    // Correlation of direction with time across an open shutter. A
    // golden sweep in frame order would track the shutter around the face.
    const moment=[0,0,0];
    rays.forEach((ray,j)=>ray.forEach((d,k)=>moment[k]+=d*(points[j][2]-.5)));
    assert(Math.hypot(...moment)*6/n<.4,'sky direction follows shutter time');
  }

  // A matte surface returns albedo/pi of the light that falls on it, from a lamp or from the sky.
  let shot=await page.evaluate(row,{boxes:[],lamps:[lamp],sky:dark,count:128,span:.1});
  const open=shot.albedo/Math.PI;
  // Points away from the centre of the lamp are farther off and shine at a slant.
  record('open ground under a lamp',centre(shot.light)/open,1/(1+.15**2),.01);
  shot=await page.evaluate(row,{boxes:[],lamps:[],sky:{...dark,lux:1},count:512,span:.1});
  record('open ground under the sky',centre(shot.light)/open,1,.01);

  // Plain plastic has to come out plain. Without `bare` the renderer grows grain on it.
  const grain=async finish=>{
    const l=(await page.evaluate(row,{boxes:[],lamps:[lamp],sky:dark,count:64,span:.1,finish})).light;
    return l.slice(1).reduce((sum,v,i)=>sum+Math.abs(v-l[i]),0)/l.reduce((a,b)=>a+b);
  };
  record('grain on plain plastic',await grain('bare'),0,.0005);
  assert(await grain('plain')>.0005,'the grain of the renderer went unnoticed');

  // A wet black ball mirrors an even sky evenly, and not as one dot for each lamp that stands for the sky.
  const dots=async wet=>{
    const l=(await page.evaluate(row,{boxes:[],lamps:[],sky:{...dark,lux:8},count:128,span:.01,wet})).light;
    const mean=l.reduce((a,b)=>a+b)/l.length;
    return Math.sqrt(l.reduce((sum,v)=>sum+(v/mean-1)**2,0)/l.length);
  };
  record('unevenness of the sky on a wet ball',await dots('plain'),0,.1);
  record('unevenness of the sky on a mapped wet ball',await dots('mapped'),0,.1);
  const unfiltered=await dots('dots');
  assert(unfiltered>.3,'separate lamps on a wet ball went unnoticed: '+unfiltered);

  // A two-texel oil map under a small and a large source of different colours.
  // Compare both halves with the equivalent solid finishes. This also catches
  // a stale upload if the first lamp's filter stays in place for the second.
  const pair={boxes:[],lamps:[{...lamp,color:0xff0000,half:[.02,.02]},
    {...lamp,color:0x0000ff,half:[.47,.47]}],sky:dark,count:64,span:.08,finish:'bare',black:true};
  const rough=[89,193],split=await page.evaluate(row,{...pair,rough});
  for(const [i,value] of rough.entries()){
    const solid=await page.evaluate(row,{...pair,rough:.8*value/255});
    const mean=l=>l.slice(i*256+40,i*256+216).reduce((x,y)=>x+y)/176;
    for(const colour of ['red','blue']){
      record(`mapped roughness ${value}/255 under the ${colour} lamp`,mean(split[colour])/mean(solid[colour]),1,.05);
    }
  }
  assert(split.red[128]>3*split.red[384],'the oil map has lost its variation');

  // An edge under a disc lamp 300 mm wide and 1 m away. Its shadow fades across width*h/(1-h).
  // The part of a disc beyond a chord gives the light at each point of the fade.
  const seen=x=>{const c=Math.max(-1,Math.min(1,x));return .5+(c*Math.sqrt(1-c*c)+Math.asin(c))/Math.PI;};
  const chord=level=>{let low=-1,high=1;for(let i=0;i<60;i++){const x=(low+high)/2;if(seen(x)<level)low=x;else high=x;}return low;};
  // The last run has a lamp a third smaller. It has to miss the limit.
  for(const [h,size] of [[.01,1],[.02,1],[.04,1],[.02,.67]]){
    const width=.3*h/(1-h),span=4*width;
    shot=await page.evaluate(row,{boxes:[{size:[.12,.001,.12],at:[-.06,h-.0005,0]}],lamps:[{...lamp,half:lamp.half.map(r=>r*size)}],sky:dark,count:512,span});
    // From above the plate hides the darker half of the fade.
    const l=shot.light,top=l.slice(-40).reduce((a,b)=>a+b)/40;
    const reach=level=>{let i=l.length-1;while(i>0&&l[i-1]>=level*top)i--;return 1000*span*(i/l.length-.5);};
    const measured=reach(.95)-reach(.6),expected=500*width*(chord(.95)-chord(.6));
    if(size===1)record(`fade below an edge ${h*1000} mm up, from 60 to 95 percent, mm`,measured,expected,.1*expected);
    else assert(Math.abs(measured-expected)>.1*expected,'a smaller lamp passed as the full one');
  }

  {
    // Compare the same samples of a wide lamp on a bare floor. The
    // elevated edge would project distinct steps beyond the subject.
    const edgeStudy={boxes:[{size:[.12,.002,.26],at:[-.06,.179,0]}],
      lamps:[{...lamp,half:[.56,.56]}],sky:dark,count:16,span:.5,radius:.25};
    const steps=await page.evaluate(row,edgeStudy);
    const soft=await page.evaluate(row,{...edgeStudy,stage:true});
    const reference=await page.evaluate(row,{...edgeStudy,count:512});
    // A sample is not a draw count when skin or hair needs another pass.
    // Check a whole long exposure and a setup with no sky.
    assert.equal(reference.taken.draws,512);
    if(reference.timed)assert(reference.taken.gpuSpanMs>0);
    else assert.equal(reference.taken.gpuSpanMs,undefined);
    const untimed=await page.evaluate(async()=>{
      const {exposureClock}=await import('/exposure.mjs');
      return exposureClock({features:new Set()})===null;
    });
    assert(untimed);
    assert.equal(steps.taken.shadowMapSize,2048);
    assert.equal(steps.taken.shadowPitchM[1],null);
    const [near,far]=steps.taken.shadowPitchM[0];
    assert(near>0&&near<far);
    // A 250 mm radius subtends the largest angle at the nearest point of this disc.
    assert(far<=2*Math.tan(1.02*Math.asin(.25))/2048);
    assert.equal(steps.taken.shadowRadiiTexels,undefined);
    assert(soft.taken.shadowRadiiTexels[0]>1);
    assert.deepEqual(steps.taken.frames,soft.taken.frames);
    // From just beyond the plate to beyond the longest shadow, ask
    // how much of each step in the light is absent from the reference.
    const stepsOff=({light})=>Math.hypot(...light.slice(263,414).map((v,i)=>
      v-light[i+262]-(reference.light[i+263]-reference.light[i+262])));
    const plain=stepsOff(steps);
    assert(plain>0,'no edge to compare');
    record('steps under a wide lamp relative to unfiltered samples',stepsOff(soft)/plain,0,.9);
    const low=await page.evaluate(row,{...edgeStudy,lamps:[],count:17,sky:{...dark,lux:1},stage:true});
    assert.equal(low.taken.frames[0],18);
    const pitch=24*Math.tan(1.02*Math.asin(.25/12))/2048;
    for(const step of low.taken.shadowPitchM[0])assert(Math.abs(step-pitch)<1e-12);
    const tiny=await page.evaluate(row,{...edgeStudy,count:16,sky:{...dark,lux:.1},stage:true});
    assert.deepEqual(tiny.taken.frames,[11,16]);
    assert(low.taken.shadowRadiiTexels[0]>soft.taken.shadowRadiiTexels[0]);
    const range=await page.evaluate(async()=>{
      const {shadowRadius}=await import('/exposure.mjs');
      return [[.1,1e-4],[.002,.004],[.1,.004],[.2,.004],[1,.05]]
        .map(([angle,metres])=>shadowRadius(angle,1,2048,metres));
    });
    assert.equal(range[0],1);
    assert.equal(range[1],1);
    assert(range[3]>range[2]&&range[2]>1);
    assert.equal(range[4],12);
  }

  // The lamp moves on an arc about a horizontal plate. The edge
  // projects to x = -r sin(angle) h/(y-h) on the floor. Compare the
  // fraction of the shutter spent in daylight at three positions.
  {
    const h=.11, y=.9, r=.55, sweep=.8, span=.084;
    const arc={boxes:[{size:[.12,.001,.23],at:[-.06,h-.0005,.01]}],
      lamps:[{...lamp,at:[0,y,r],half:[.0001,.0001]}],sky:dark,count:128,radius:.24,span};
    const moving=await page.evaluate(row,{...arc,sweep});
    const frozen=await page.evaluate(row,arc);
    const reach=r*Math.sin(.5*sweep)*h/(y-h);
    const error=({light})=>{
      const lit=light.slice(-40).reduce((s,x)=>s+x)/40;
      return Math.max(...[.21,.53,.79].map(f=>{
        const i=Math.floor((.5+reach*f/span)*light.length);
        const x=((i+.5)/light.length-.5)*span;
        const expected=.5+Math.asin(x*(y-h)/(h*r))/sweep;
        return Math.abs(light[i]/lit-expected);
      }));
    };
    record('turning lamp, fraction of shutter in light',error(moving),0,.05);
    assert(error(frozen)>.25,'a still lamp passed for a moving lamp');
  }

  // The light behind a sliding edge rises evenly over the distance that it covers.
  const slide=.02;
  shot=await page.evaluate(row,{boxes:[],lamps:[lamp],sky:dark,count:512,span:.04,slide});
  const lit=shot.light.slice(-40).reduce((a,b)=>a+b)/40,first=level=>shot.light.findIndex(v=>v>=level*lit)*40/512;
  record('blur of an edge that slides 20 mm, from 10 to 90 percent, mm',first(.9)-first(.1),16,.4);

  // Hold the same edge 1 m from the camera throughout the shutter.
  // Its circle of confusion at that depth has diameter D |1 - z/f|.
  // The light comes from a circular pupil, so the same chord law applies.
  for(const [diameter,focusM] of [[7,.5],[2.4,.5],[7,2],[7,1]]){
    const span=.02;
    const {light}=await page.evaluate(row,{boxes:[],lamps:[lamp],sky:dark,count:512,
      span,slide:0,lens:diameter*.0005,focusM});
    const bright=light.slice(-40).reduce((a,b)=>a+b)/40;
    const at=fraction=>light.findIndex(v=>v>=fraction*bright)*span*1000/light.length;
    const width=diameter*Math.abs(1-1/focusM)*chord(.9);
    record(`fixed edge at 1 m, ${diameter} mm pupil, ${focusM} m focus, 10 to 90 percent, mm`,
      at(.9)-at(.1),width,.16);
    record(`centre of the edge, ${diameter} mm pupil, ${focusM} m focus, mm`,at(.5),span*500,.08);
  }

  // The middle of a slot as deep as it is wide sees the sine of its half angle of an even sky.
  const wall=.05,gap=.01,z=.2;
  shot=await page.evaluate(row,{boxes:[-1,1].map(s=>({size:[wall,gap,z],at:[s*(wall+gap)/2,gap/2,0]})),lamps:[],
    sky:{...dark,lux:1},count:1024,span:.02});
  record('light at the bottom of a slot 10 mm deep and wide',centre(shot.light)/open,Math.sin(Math.atan(.5)),.05);
  // Light from the side falls on a wall and not on the ground. All that the ground gets comes from the wall.
  // A point c in front of the middle of a wall a high and 2b wide sees it under a known form factor.
  const a=.12,b=.15,stand=.05;
  const seenBy=c=>(Math.atan(b/c)-c/Math.hypot(a,c)*Math.atan(b/Math.hypot(a,c)))/Math.PI;
  const aside={boxes:[{size:[.01,a,2*b],at:[-stand-.005,a/2,0],color:0xffbcbc}],
    // Just below the ground, which this lamp must not light.
    lamps:[{at:[1,-.001,1e-4],half:[1e-5,1e-5],lux:256,color:0xffffff}],sky:dark,count:16,span:.08,radius:.3};
  const [without,corner]=[await page.evaluate(row,aside),await page.evaluate(row,{...aside,bounce:1024})];
  // The linear green of the wall's 0xbc. Light at the wall has come 1.05 m instead of 1 m.
  const pale=((188/255+.055)/1.055)**2.4,falls=256/(1+stand)**2;
  const ratio=(key,own)=>corner[key].reduce((sum,v,i)=>sum+(v-without[key][i])/(open*falls*own*seenBy(stand+aside.span*((i+.5)/512-.5))),0)/512;
  record('light on the ground from a lit wall',ratio('light',pale),1,.03);
  record('the same in red, of which this wall returns all',ratio('red',1),1,.03);
  assert(Math.abs(ratio('light',1)-1)>.03,'a grey wall passed as a white one');
  record('share of the light lost at the wall',corner.taken.reflected.lost,0,.03);

  // Inside a matte ball reflected light is the same everywhere: what comes in, times the share returned, over the whole area.
  // Compare the mean of a wide view.
  const ball={boxes:[],lamps:[{at:[0,1,1e-4],half:[1e-4,1e-4],lux:16,color:0xffffff}],sky:dark,count:16,span:.6,room:.8,radius:1};
  const [direct,both]=[await page.evaluate(row,ball),await page.evaluate(row,{...ball,bounce:512})];
  const enters=16*2*Math.PI*(1-Math.sqrt(1-.8**2))/(4*Math.PI*.8**2);
  record('first reflection inside a matte ball',both.light.reduce((sum,v,i)=>sum+v-direct.light[i],0)/512/(open*direct.albedo*enters),1,.03);

  // Light that is the same everywhere shows every lamp that stands out. Without a search each ray that lands gets a lamp.
  const scatter=shot=>{
    const got=shot.light.map((v,i)=>v-direct.light[i]),mean=got.reduce((x,y)=>x+y)/got.length;
    return Math.sqrt(got.reduce((sum,v)=>sum+(v/mean-1)**2,0)/got.length);
  };
  record('scatter of light inside a matte ball',scatter(both),0,.01);
  const blind=scatter(await page.evaluate(row,{...ball,bounce:512,search:1}));
  assert(blind>.02,'lamps wherever a ray lands went unnoticed: '+blind);

  // Skin is drawn twice, once without its colour. It must still send light back in that colour.
  const flesh={...ball,skin:'spread'};
  const [plain,warm]=[await page.evaluate(row,flesh),await page.evaluate(row,{...flesh,bounce:512})];
  record('the same inside a ball of skin',warm.light.reduce((sum,v,i)=>sum+v-plain.light[i],0)/512/(open*plain.albedo*enters),1,.03);

  // Nothing comes back from a black room, whatever shines in it.
  const night={boxes:[{size:[.02,.02,.02],at:[0,.01,0]}],lamps:[{...lamp,lux:16}],sky:{...dark,lux:1},count:32,span:.1,finish:'bare',black:true};
  const [silent,asked]=[await page.evaluate(row,night),await page.evaluate(row,{...night,bounce:64})];
  assert(silent.light.some(v=>v>0),'the black room shows no shine to compare');
  record('change of a black room',Math.max(...asked.light.map((v,i)=>Math.abs(v-silent.light[i]))),0,0);

  // A lamp that stands for a piece of wall must not glint in oily skin, which would shine brighter than the wall.
  // The least trace counts, because at grazing angles it grows a hundredfold.
  const oily={...aside,skin:'oily',black:true,lamps:[...aside.lamps,{...lamp,lux:16}]};
  const [calm,beside]=[await page.evaluate(row,oily),await page.evaluate(row,{...oily,bounce:256})];
  assert(calm.light.some(v=>v>0),'the oily skin shows no shine to compare');
  record('glint of a lit wall in black oily skin',Math.max(...beside.light.map((v,i)=>Math.abs(v-calm.light[i])))/(falls*pale/Math.PI),0,0);

  // The sharp shadow of a skin plate 20 mm above skin. Light from the bright side seeps under the edge.
  // Expected is a step under Burley's profile: a photon that travels r in a random direction crosses the edge or not.
  const seep=d=>{
    const n=4000,r=Array.from({length:n},(_,i)=>{
      let low=0,high=60*d;
      for(let k=0;k<50;k++){const m=(low+high)/2;if(1-.25*Math.exp(-m/d)-.75*Math.exp(-m/3/d)<(i+.5)/n)low=m;else high=m;}
      return low;
    });
    return x=>r.reduce((sum,q)=>sum+1-Math.acos(Math.max(-1,Math.min(1,x/q)))/Math.PI,0)/n;
  };
  const skin={boxes:[{size:[.02,.002,.04],at:[-.02,.019,0]}],lamps:[{...lamp,at:[-.5,1,1e-4],half:[5e-4,5e-4]}],sky:dark,count:64,span:.016,radius:.04};
  const sharp=await page.evaluate(row,{...skin,skin:'dry'}),soft=await page.evaluate(row,{...skin,skin:'spread'});
  for(const [colour,key,d] of [['red','red',.51],['green','light',.23],['blue','blue',.18]]){
    const step=sharp[key],low=step.slice(0,60).reduce((a,b)=>a+b)/60,high=step.slice(-60).reduce((a,b)=>a+b)/60;
    const edge=step.findLastIndex(v=>v<(low+high)/2)+.5,lit=seep(d);
    const expected=step.map((_,i)=>lit(1000*skin.span*(i-edge)/step.length));
    const error=row=>Math.sqrt(row.reduce((sum,v,i)=>sum+((v-low)/(high-low)-expected[i])**2,0)/row.length);
    record(`error of the ${colour} light under the edge of a shadow on skin`,error(soft[key]),0,.015);
    assert(error(step)>.03,'skin without scattering passed as skin');
  }
  // The camera sees through a wall that faces away. It must not count as standing in front of the skin.
  // In a whole-body picture such a wall switched the scattering off. Here it reflects a little and only put the skin
  // at a wrong depth, which changes the light by 1.2 percent.
  // The sheet also adds a little light everywhere, so compare what scattering changes with and without it.
  const [hard,veiled]=[await page.evaluate(row,{...skin,skin:'dry',veil:true}),await page.evaluate(row,{...skin,skin:'spread',veil:true})];
  const seeps=sharp.light.map((v,i)=>soft.light[i]-v),top=Math.max(...sharp.light);
  assert(Math.max(...seeps.map(Math.abs))>.2*top,'no light seeps under this edge');
  record('change of scattering behind a wall that faces away',
    Math.max(...seeps.map((v,i)=>Math.abs(veiled.light[i]-hard.light[i]-v)))/top,0,.005);
  // A wall that hangs on a bone looks like a fixed one. Near anything with bones, the many lamps on a lit wall
  // all had the cone of the first one, and the ground close to the wall got twice the light.
  const still={...aside,span:.6,bounce:64,sheer:true},hung=still.boxes.map(b=>({...b,hung:true}));
  const [fixed,boned]=[await page.evaluate(row,still),await page.evaluate(row,{...still,boxes:hung})];
  assert(boned.taken.reflected.frames>30,'no reflected light to compare');
  record('largest change when a wall hangs on a bone',
    Math.max(...boned.light.map((v,i)=>Math.abs(v-fixed.light[i])))/Math.max(...fixed.light),0,.01);
  // Each of a few lamps on a lit wall draws a patch of its own on the ground. On skin they are evened out, which
  // must bring the light closer to that of many lamps. Look from 10 to 160 mm in front of the wall, in a wide view.
  const wide={...aside,span:.6},from=o=>page.evaluate(row,{...wide,...o}).then(r=>r.light.slice(222,350));
  const [unlit,many,patchy,even]=[await from({skin:'dry'}),await from({skin:'dry',bounce:2048}),
    await from({skin:'dry',bounce:64}),await from({skin:'spread',bounce:64})];
  const miss=l=>Math.sqrt(l.reduce((sum,v,i)=>sum+(v-many[i])**2,0)/many.reduce((sum,v,i)=>sum+(v-unlit[i])**2,0));
  record('error of 64 lamps on skin, as a share of that on dry ground',miss(even)/miss(patchy),0,.8);
  // A white plate lies on black skin and both see only reflected light. There is nothing to spread, not even in the
  // pixels along the edges that hold a little of both.
  const plate={...aside,bounce:256,black:true,boxes:[...aside.boxes,{size:[.02,.0001,.3],at:[.0103,.00005,0],color:0xffffff}]};
  const [bare,coated]=[await page.evaluate(row,{...plate,skin:'dry'}),await page.evaluate(row,{...plate,skin:'spread'})];
  record('change at the edges of a white plate on black skin',
    Math.max(...coated.light.map((v,i)=>Math.abs(v-bare.light[i])))/Math.max(...bare.light),0,.03);
  // Light spreads, the colours of the skin do not. Under even light a brown patch keeps its sharp edge.
  // The lamp is bright because frames pass the canvas in steps of 3 percent where they are darkest.
  // One percent of red remains. A second bounce inside rough skin takes its colour twice, which `colour` leaves out.
  const painted={...skin,boxes:[],lamps:[{...skin.lamps[0],lux:16}],paint:[205,150,120,255,70,38,24,255]};
  const before=await page.evaluate(row,{...painted,skin:'dry'}),after=await page.evaluate(row,{...painted,skin:'spread'});
  for(const [colour,key] of [['red','red'],['green','light'],['blue','blue']]){
    assert(before[key][100]>2*before[key][400],'the patch was not painted');
    record(`largest change of ${colour} at the edge of a painted patch`,Math.max(...after[key].map((v,i)=>Math.abs(v/before[key][i]-1))),0,.02);
  }
  // A sheet of skin with the lamp behind it. The light has the cosine at the side where it enters, fades along its way
  // and leaves in the lobe that the renderer gives it.
  const below=[.5,-1,0],far=Math.hypot(...below),steep=1/far,glow=.2,depth=.003;
  const leaves=[below[0]/far,.35-steep],lobe=(-leaves[1]/Math.hypot(...leaves))**4;
  const sheet=await page.evaluate(backlit,{shape:{sheet:depth},at:below,glow,span:.02});
  const middle=sheet.red.slice(118,138).reduce((a,b)=>a+b)/20;
  record('light through a sheet of skin, as a share of its cosine and depth',
    middle/(glow*sheet.strength*steep*lobe*Math.exp(-depth/steep/.0018)),1,.03);
  // The side of a ball that the lamp shines on gets nothing from behind. It used to get the full light without any depth.
  // From .86 of the radius on, this ball faces a lamp that is almost behind it.
  const orb={shape:{ball:.02},at:[.6,-1,0],span:.042},[clear,shut]=[await page.evaluate(backlit,{...orb,glow}),await page.evaluate(backlit,{...orb,glow:0})];
  const rim=clear.red.map((v,i)=>[((i+.5)/128-1)*1.05,v,shut.red[i]]).filter(([x])=>x>.89&&x<.97);
  assert(rim.length>8&&rim.every(([,,v])=>v>.002),'the lamp does not reach this side of the ball');
  record('light from behind on the lit side of a ball',Math.max(...rim.map(([,v,w])=>Math.abs(v-w)))/(glow*clear.strength),0,.01);
  // No light is transmitted. Both samples see the same reflection, even
  // where a bright glint adjoins a deep shadow. Check every linear pixel.
  const polished=await page.evaluate(backlit,{...orb,glow:0,polished:true});
  assert(Math.max(...polished.red)>Math.max(...shut.red),'missing surface reflection');
  record('negative light next to a reflection on opaque skin',polished.minimum,0,0);
  // Hair of clear glass gives back all the light it gets, and coloured hair gives back less.
  const slants=[0,30,60,75],glass=await page.evaluate(hair,{slants,sigma:[0,.2,1]});
  for(const [i,{sum}] of glass.entries()){
    record(`light from clear hair at ${slants[i]} degrees`,sum[0],1,.01);
    assert(sum[0]>sum[1]&&sum[1]>sum[2]&&sum[2]>.05,'coloured hair keeps no light');
  }
  // The scales of a hair lean to the root by 3 degrees and move its white streak twice as far.
  for(const [i,{brightest}] of (await page.evaluate(hair,{slants:[0,20,-35],sigma:[30,30,30]})).entries())
    record(`streak of black hair seen at ${[0,20,-35][i]} degrees`,brightest,-[0,20,-35][i]-6,1.5);
  // In a photograph it lies on the side of the root, whichever way the hairs run.
  const span=1.2,small={at:[.3,1.2,0],span},paper=await page.evaluate(mat,{...small,paper:true});
  const slant=i=>{const x=((i+.5)/256-.5)*span;return (Math.atan(-x)+Math.atan((.3-x)/1.2))*180/Math.PI;};
  for(const turned of [false,true]){
    const strands=(await page.evaluate(mat,{...small,turned})).map((v,i)=>v/paper[i]);
    // Take the middle of everything above half of the peak.
    const top=Math.max(...strands),over=strands.map((v,i)=>[v-top/2,slant(i)]).filter(([v])=>v>0),weight=over.reduce((s,[v])=>s+v,0);
    record(`streak on a mat of hair, ${turned?'turned round':'root on the left'}`,over.reduce((s,[v,d])=>s+v*d,0)/weight,turned?6:-6,2.5);
  }
  // A lock that swings turns a little more from point to point. That must not lift it out of a shadow.
  const lock={at:[1.2,.8,0],span:.06,colour:[.1,.06,.04],swing:1},shaded=await page.evaluate(mat,{...lock,bar:true}),unshaded=await page.evaluate(mat,lock);
  // The shadow reaches 10 mm to the left of the bar, over 45 of the 256 points.
  const under=l=>l.slice(92,122).reduce((a,b)=>a+b)/30;
  assert(under(unshaded)>1e-3,'no light on the lock');
  record('light on a swinging lock in the shadow of a bar',under(shaded)/under(unshaded),0,.02);
  // Joints that move nothing, such as the feet in a study of a head, do not count for the size of the shadow map.
  const moved=await page.evaluate(async()=>{
    const T=await import('three/webgpu'),{reaches}=await import('/scene.mjs');
    const box=new T.BoxGeometry(.2,.2,.2),n=box.attributes.position.count,joints=[new T.Bone(),new T.Bone(),new T.Bone()];
    joints[1].position.set(0,.5,0);
    joints[2].position.set(0,-1.5,0);
    box.setAttribute('skinIndex',new T.BufferAttribute(new Uint16Array(4*n).map((_,i)=>[0,1,2,0][i%4]),4));
    box.setAttribute('skinWeight',new T.BufferAttribute(new Float32Array(4*n).map((_,i)=>[.5,.5,0,0][i%4]),4));
    const mesh=new T.SkinnedMesh(box);
    mesh.add(...joints);
    mesh.updateMatrixWorld(true);
    mesh.bind(new T.Skeleton(joints));
    const scene=new T.Scene();
    scene.add(mesh);
    return reaches(scene).map(({bone,box})=>[joints.indexOf(bone),box.min.y,box.max.y]);
  });
  assert.equal(JSON.stringify(moved.map(([j,low,high])=>[j,+low.toFixed(6),+high.toFixed(6)])),'[[0,-0.1,0.1],[1,-0.6,-0.4]]');
  const mean=l=>l.slice(-60).reduce((a,b)=>a+b)/60;
  record('light on open skin after spreading',mean(soft.light)/mean(sharp.light),1,.01);
  console.log(JSON.stringify({ok:results.every(r=>r.ok),adapter,results},null,2));
  assert(results.every(r=>r.ok));
} finally {
  await browser?.close();
  server.kill();
}
