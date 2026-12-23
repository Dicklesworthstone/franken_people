/** Add up the shape targets that always move in step, as left and right do in a squat.
 *
 * The renderer keeps every target of every person in one 128 MiB store, and two people who squat
 * bring 14 each. Targets whose weights stay in one ratio through the whole clip give the same skin
 * as a single target that holds their weighted sum. Works in place, and returns how many are left.
 */
export function mergeTargets(mesh,clip) {
  const weights=mesh.morphTargetInfluences,count=weights?.length??0;
  const track=clip?.tracks.find(t=>t.name===mesh.name+'.morphTargetInfluences');
  if(count<2)return count;
  const values=track?track.values:Float32Array.from(weights);
  const keys=values.length/count,groups=new Map(),from=[];
  for(let i=0;i<count;i++){
    const column=Array.from({length:keys},(_,k)=>values[k*count+i]);
    const peak=column.reduce((a,x)=>Math.abs(x)>Math.abs(a)?x:a,0);
    const course=peak?column.map(x=>x/peak).join():'';
    // A target that never acts joins any group with the share 0.
    if(!groups.has(course)&&peak)groups.set(course,{first:i,peak});
    from.push([course,peak]);
  }
  const kept=[...groups.values()],order=[...groups.keys()];
  if(!kept.length||kept.length===count)return count;
  const shares=from.map(([course,peak])=>peak?[order.indexOf(course),peak/groups.get(course).peak]:[0,0]);
  for(const [name,targets] of Object.entries(mesh.geometry.morphAttributes)){
    kept.forEach(({first},g)=>{
      const sum=targets[first].array;
      shares.forEach(([to,share],i)=>{
        if(to!==g||i===first||!share)return;
        const more=targets[i].array;
        for(let k=0;k<sum.length;k++)sum[k]+=share*more[k];
      });
    });
    mesh.geometry.morphAttributes[name]=kept.map(({first})=>targets[first]);
  }
  const pick=row=>kept.map(({first})=>row[first]);
  if(track)track.values=Float32Array.from(Array.from({length:keys},(_,k)=>pick(values.subarray(k*count,(k+1)*count))).flat());
  mesh.morphTargetInfluences=pick(weights);
  mesh.morphTargetDictionary=Object.fromEntries(kept.map(({first},g)=>[String(first),g]));
  mesh.userData.shares=shares;
  return kept.length;
}

/** The weights as the file has them, one for each of its own targets. */
export function targetWeights(mesh) {
  const now=mesh.morphTargetInfluences;
  return mesh.userData.shares?.map(([to,share])=>share*now[to])??now?.slice()??[];
}
