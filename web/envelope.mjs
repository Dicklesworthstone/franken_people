/**
 * The anatomy GLB has a transparent envelope on the same joints as the
 * opaque anatomy. A transparent SkinnedMesh sends the entire scene to the
 * native node path, losing the studio's staged shadows. Resolve just this
 * layer to ordinary triangles. Leave its original node in the mixer so
 * both the bone transforms and the shape tracks follow every seek.
 */
export function poseEnvelope(T, model) {
  if (model.asset?.generator!=='FrankenPeople') return;
  const shells = [];
  model.scene.traverseVisible(node=>{
    if (node.isSkinnedMesh && node.userData.fittedEnvelope===true &&
        node.userData.layer==='envelope' && node.material?.transparent) shells.push(node);
  });
  if (!shells.length) return;
  const draws = shells.map(source=>{
    const g = source.geometry;
    const {position,normal,skinIndex,skinWeight} = g.attributes;
    const shapes = g.morphAttributes.position ?? [];
    const turns = g.morphAttributes.normal ?? [];
    if (!g.index || !position || !normal || !skinIndex || !skinWeight ||
        g.groups.length || source.children.length ||
        (shapes.length && !g.morphTargetsRelative) || turns.length!==shapes.length ||
        [position,normal,...shapes,...turns].some(a=>a.count!==position.count || a.itemSize!==3) ||
        [skinIndex,skinWeight].some(a=>a.count!==position.count || a.itemSize!==4))
      throw Error('Expected a fitted envelope with indexed triangles and matching normal targets.');
    const count = position.count;
    const points = new T.BufferAttribute(new Float32Array(3*count),3);
    const normals = new T.BufferAttribute(new Float32Array(3*count),3);
    const geometry = new T.BufferGeometry();
    geometry.setIndex(g.index);
    geometry.setAttribute('position',points);
    geometry.setAttribute('normal',normals);
    const mesh = new T.Mesh(geometry, source.material);
    mesh.name = source.name+'_posed';
    mesh.userData = source.userData;
    mesh.matrixAutoUpdate = false;
    mesh.frustumCulled = false;
    mesh.castShadow = false;
    mesh.receiveShadow = source.receiveShadow;
    mesh.renderOrder = source.renderOrder;
    source.parent.add(mesh);
    source.visible = false;

    const {bones,boneInverses} = source.skeleton;
    const matrices = bones.map(()=>new T.Matrix4());
    // Keep the authored precision and do no decoding in the vertex loop.
    function values(a) {
      if (!a.normalized && !a.isInterleavedBufferAttribute) return a.array;
      return Float64Array.from({length:a.count*a.itemSize},
        (_,i)=>a.getComponent(Math.floor(i/a.itemSize),i%a.itemSize));
    }
    const p = values(position), n = values(normal);
    const ids = values(skinIndex), weights = values(skinWeight);
    const tracks = shapes.map((a,k)=>({dp:values(a),dn:values(turns[k]),k}));
    const direction = new T.Vector3();
    function pose() {
      mesh.matrix.copy(source.matrix);
      mesh.matrixWorldNeedsUpdate = true;
      for (let j=0;j<bones.length;j++) {
        matrices[j].multiplyMatrices(source.bindMatrixInverse,bones[j].matrixWorld)
          .multiply(boneInverses[j]).multiply(source.bindMatrix);
      }
      const active = tracks.filter(({k})=>source.morphTargetInfluences[k]!==0);
      for (let i=0;i<count;i++) {
        const at = 3*i;
        let a=p[at], b=p[at+1], c=p[at+2], dx=n[at], dy=n[at+1], dz=n[at+2];
        for (let j=0;j<active.length;j++) {
          const {dp,dn,k} = active[j], w = source.morphTargetInfluences[k];
          a+=w*dp[at]; b+=w*dp[at+1]; c+=w*dp[at+2];
          dx+=w*dn[at]; dy+=w*dn[at+1]; dz+=w*dn[at+2];
        }
        let x=0,y=0,z=0,nx=0,ny=0,nz=0;
        for (let k=4*i;k<4*i+4;k++) {
          const w = weights[k];
          if (!w) continue;
          const m = matrices[ids[k]].elements;
          // Homogeneous positions have w=1. Translation never moves a normal.
          x+=w*(m[0]*a+m[4]*b+m[8]*c+m[12]);
          y+=w*(m[1]*a+m[5]*b+m[9]*c+m[13]);
          z+=w*(m[2]*a+m[6]*b+m[10]*c+m[14]);
          nx+=w*(m[0]*dx+m[4]*dy+m[8]*dz);
          ny+=w*(m[1]*dx+m[5]*dy+m[9]*dz);
          nz+=w*(m[2]*dx+m[6]*dy+m[10]*dz);
        }
        points.setXYZ(i,x,y,z);
        direction.set(nx,ny,nz).normalize();
        normals.setXYZ(i,direction.x,direction.y,direction.z);
      }
      points.needsUpdate = normals.needsUpdate = true;
      geometry.boundingSphere = geometry.boundingBox = null;
    }
    return {pose,vertices:count,triangles:g.index.count/3,targets:shapes.length,opacity:mesh.material.opacity};
  });
  let last;
  return {
    layers:draws.map(({vertices,triangles,targets,opacity})=>({vertices,triangles,targets,opacity})),
    update(time) {
      if (time===last) return;
      model.scene.updateMatrixWorld(true);
      for (const draw of draws) draw.pose();
      last=time;
    },
  };
}
