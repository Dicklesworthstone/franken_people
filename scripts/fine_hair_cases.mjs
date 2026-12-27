// Geometry checks for check_fine_hair.mjs. Playwright sends each function to the studio page,
// so its imports and helpers live inside the function. These checks require no GPU draws.
/** Runs in the page. Put a fringe at the eye and a long brow far from it. Neither belongs where distance would put it. */
export async function roles() {
  const T=await import('three/webgpu'),{bothSides,fineHair}=await import('/fine_hair.mjs');
  const camera=new T.PerspectiveCamera(30,1,.01,10);
  camera.position.z=.1;
  const run=(scalp,brows,steps,legacy=false)=>{
    const root=new T.Group(),points=[],index=[];
    const add=(name,g)=>{
      const mesh=new T.Mesh(g,new T.MeshBasicMaterial());
      mesh.name=mesh.material.name=name;
      root.add(mesh);
      return mesh;
    };
    add('Corneal film and sclera',new T.SphereGeometry(.001,8,6));
    for(const [n,count] of steps.entries()){
      const from=points.length/3;
      const x=scalp&&!n?0:.08;
      for(let j=0;j<count;j++)for(const side of [-1,1])points.push(x+side*4e-5,j*(x ? .006 : .001),0);
      for(let j=0;j<count-1;j++){const k=from+2*j;index.push(k,k+1,k+2,k+1,k+3,k+2);}
    }
    const g=new T.BufferGeometry();
    g.setAttribute('position',new T.Float32BufferAttribute(points,3));
    g.setAttribute('normal',new T.Float32BufferAttribute(points.map((_,i)=>+(i%3===2)),3));
    g.setIndex(index);
    g.userData={part:'hair',brows};
    if(scalp&&!legacy)g.userData.groom='frankenpeople.groom/2';
    if(!scalp){
      g.morphAttributes.position=[new T.Float32BufferAttribute(new Float32Array(points.length),3)];
      g.morphTargetsRelative=true;
    }
    const mesh=add('Hair',g);
    bothSides(mesh);
    const pick=fineHair(root),face=root.getObjectByName('Hair fine 0');
    if(face&&face.geometry.attributes.position.getX(0)<.07)throw Error('A fringe became a brow');
    if(mesh.visible!==scalp||g.index.count!==(scalp?(steps[0]-1)*12:0))throw Error('Lost the scalp boundary');
    return pick?pick(camera,4096).strands:0;
  };
  const mixed=run(true,2,[5,5,5,6,6]),fixed=run(true,0,[6]),separate=run(false,1,[5,6]);
  const legacy=run(true,1,[5,5,6],true),oldFixed=run(true,0,[6],true);
  let refused=0;
  for(const [scalp,brows,steps] of [[true,-1,[5]],[true,2,[5,6]],[false,1,[5,5,6]],[true,1,[5,4,6]]]){
    try{run(scalp,brows,steps);}
    catch(error){
      if(!/^(Invalid brow count|Unexpected strands before the brows|Unexpected brow strip)$/.test(error.message))throw error;
      refused++;
    }
  }
  return {mixed,fixed,separate,refused,legacy,oldFixed};
}

/** Runs in the page. Hairs of two lids that turn against each other, and how far the drawn hairs lie from them in mm. */
export async function lids(samples) {
  const T=await import('three/webgpu'),{fineHair}=await import('/fine_hair.mjs');
  const model=new T.Group(),head=new T.Group(),paint=(name,geometry)=>{
    const mesh=new T.Mesh(geometry,new T.MeshBasicMaterial());
    mesh.material.name=name;
    head.add(mesh);
    return mesh;
  };
  // The head is turned and off the middle, as in a walk.
  head.position.set(.3,1.6,.1);
  head.rotation.set(.2,.5,-.1);
  model.add(head);
  for(const x of [-.03,.03])paint('Corneal film and sclera',new T.SphereGeometry(.001,8,6).translate(x,0,-.02));
  const points=[],index=[],shapes=[[],[]];
  for(let i=0;i<300;i++) {
    const lid=i%2?1:-1,x=(i%30-15)*.001,y=lid*(.004+(i%7)*3e-4),from=points.length/3;
    for(let j=0;j<=6;j++)for(const side of [-1,1]) {
      const p=[x+side*3.5e-5,y+lid*j*5e-4,j*8e-4];
      points.push(...p);
      // Each lid turns by about half a radian around a line behind it. The second shape lifts both.
      shapes[0].push(0,-lid*.5*(p[2]+.012),lid*.5*p[1]);
      shapes[1].push(0,.004,p[0]*.1);
    }
    for(let j=0;j<6;j++){const k=from+2*j;index.push(k,k+1,k+2,k+1,k+3,k+2);}
  }
  const geometry=new T.BufferGeometry(),three=v=>new T.BufferAttribute(new Float32Array(v),3);
  geometry.setAttribute('position',three(points));
  // Tag both sides of each step in red so we can find it after grouping the hairs.
  geometry.setAttribute('color',three(points.map((_,i)=>i%3===0?Math.floor(i/6)/4096:0)));
  geometry.setAttribute('normal',three(points.map((_,i)=>+(i%3===2))));
  geometry.morphAttributes.position=shapes.map(three);
  geometry.morphTargetsRelative=true;
  geometry.setIndex(index);
  const mesh=paint('Hair',geometry);
  mesh.updateMorphTargets();
  mesh.name='lashes';
  const camera=new T.PerspectiveCamera(30,1,.01,10);
  camera.position.set(.3,1.6,.2);
  // The studio frames the bind pose before it asks for a width. An unplaced copy can reach the world origin.
  const bounds=()=>new T.Box3().setFromObject(model,true);
  const before=bounds(),pick=fineHair(model,samples),after=bounds(),rows=[];
  const shiftMm=1e3*Math.max(before.min.distanceTo(after.min),before.max.distanceTo(after.max));
  const p=new T.Vector3(),q=new T.Vector3(),a=new T.Vector3(),b=new T.Vector3();
  // Compare both edges up close and the centre of the widened strip in the live view.
  function miss(weights,version){
    model.updateMatrixWorld(true);
    const step=version&&samples===1?4:2,seen=new Set();
    let worst=0;
    function posed(v,i){
      v.fromArray(points,i);
      shapes.forEach((shape,k)=>{v.x+=weights[k]*shape[i];v.y+=weights[k]*shape[i+1];v.z+=weights[k]*shape[i+2];});
      v.applyMatrix4(head.matrixWorld);
    }
    head.traverse(n=>{
      if(!n.isMesh||!n.visible||n.name!=='lashes fine '+version)return;
      const {position,color}=n.geometry.attributes;
      for(let i=0;i<position.count;i+=step){
        const id=color.getX(i)*4096;
        if(!Number.isInteger(id)||id<0||id>=points.length/6||seen.has(id))throw Error('Unexpected lash step');
        seen.add(id);
        posed(a,6*id);posed(b,6*id+3);
        p.fromBufferAttribute(position,i).applyMatrix4(n.matrixWorld);
        q.fromBufferAttribute(position,i+step-1).applyMatrix4(n.matrixWorld);
        if(version)worst=Math.max(worst,p.lerp(q,.5).distanceTo(a.lerp(b,.5)));
        else worst=Math.max(worst,p.distanceTo(a),q.distanceTo(b));
      }
    });
    if(seen.size!==points.length/6)throw Error('Lost lash steps');
    return worst*1e3;
  }
  for(const pixels of [4096,256]){
    const {version}=pick(camera,pixels);
    for(const weights of [[0,0],[1,0],[.4,1]]) {
      // The planted fault keeps the hairs at the previous pose.
      const staleMm=miss(weights,version);
      weights.forEach((w,k)=>{mesh.morphTargetInfluences[k]=w;});
      const next=pick(camera,pixels);
      rows.push({pixels,weights,version:next.version,strands:next.strands,missMm:miss(weights,next.version),staleMm});
    }
  }
  return {samples,rows,shiftMm,left:mesh.visible};
}

/** Runs in the page. Sample the cross-section of a taper, from wider than a pixel down to a point. */
export async function footprint() {
  const T=await import('three/webgpu'),{bothSides,fineHair}=await import('/fine_hair.mjs');
  const root=new T.Group(),size=256,pixel=.00025,widths=[2.2,1.25,1,.5,.0625,0];
  const camera=new T.PerspectiveCamera(2*Math.atan(size*pixel/2)*180/Math.PI,1,.01,10);
  camera.position.z=1;
  const eye=new T.Mesh(new T.PlaneGeometry(.001,.001),new T.MeshBasicMaterial());
  eye.material.name='Corneal film and sclera';
  const g=new T.BufferGeometry(),mesh=new T.Mesh(g,new T.MeshBasicMaterial()),points=[],normals=[],index=[];
  mesh.name='strip';
  mesh.material.name='Hair';
  for(const [j,width] of widths.entries()) {
    for(const side of [-1,1]) {
      points.push(side*width*pixel/2,j*.001,0);
      normals.push(side*.6,0,.8);
    }
    const i=2*j;
    if(j)index.push(i-2,i-1,i,i-1,i+1,i);
  }
  g.setAttribute('position',new T.Float32BufferAttribute(points,3));
  g.setAttribute('normal',new T.Float32BufferAttribute(normals,3));
  g.setIndex(index);
  bothSides(mesh);
  root.add(eye,mesh);
  const pick=fineHair(root,1),{version,samples}=pick(camera,size);
  const strip=root.getObjectByName('strip fine 1'),{position,normal,color}=strip.geometry.attributes;
  if(!strip.visible||version!==1||samples!==1)throw Error('Expected the single-sample live strip');
  const rows=widths.map((width,j)=>{
    const section=[0,1,2,3].map(k=>{
      const i=4*j+k;
      return {x:position.getX(i)/pixel,alpha:color.getW(i),tilt:normal.getX(i)/.6};
    });
    let area=0,square=0,error=0;
    for(let i=0;i<3;i++){
      const a=section[i],b=section[i+1],dx=b.x-a.x;
      if(dx<0)throw Error('Folded strand');
      area+=dx*(a.alpha+b.alpha)/2;
      // Alpha times squared tilt is cubic between corners. Simpson's rule is exact here.
      const middle=(a.alpha+b.alpha)/2*((a.tilt+b.tilt)/2)**2;
      square+=dx*(a.alpha*a.tilt**2+4*middle+b.alpha*b.tilt**2)/6;
    }
    for(let x=-2;x<=2;x+=1/64){
      let actual=0;
      for(let i=0;i<3;i++){
        const a=section[i],b=section[i+1];
        if(x>=a.x&&x<b.x)actual=a.alpha+(b.alpha-a.alpha)*(x-a.x)/(b.x-a.x);
      }
      const overlap=Math.max(0,Math.min(width/2,x+.5)-Math.max(-width/2,x-.5));
      error=Math.max(error,Math.abs(actual-overlap));
    }
    return {width,area,error,meanSquare:width?square/area:null,peak:Math.max(...section.map(p=>p.alpha))};
  });
  return {vertices:position.count,indices:strip.geometry.index.count,rows};
}
