/** Check the offline viewer against its measured fits and every embedded camera view. */
import assert from 'node:assert/strict';
import {mkdir,writeFile} from 'node:fs/promises';
import {createRequire} from 'node:module';
import path from 'node:path';
import {pathToFileURL} from 'node:url';

const {chromium}=createRequire(new URL('../out/vis/package.json',import.meta.url))('playwright-core');
const [source,output,diagnostic]=process.argv.slice(2);
assert(source && output,'expected STUDY.html and NEW_DIR');
assert(!diagnostic || diagnostic==='--expect-incomplete','unknown viewer test option');
await mkdir(output);
const browser=await chromium.launch({
    executablePath:process.env.CHROMIUM_PATH ?? '/Applications/Google Chrome.app/Contents/MacOS/Google Chrome',
    headless:true,args:['--no-first-run','--mute-audio']
});
const results=[];
try {
    for (const mobile of [false,true]) {
        const viewport=mobile?{width:390,height:844}:{width:1400,height:950};
        const name=mobile?'phone':'desktop';
        const context=await browser.newContext({
            offline:true,viewport,isMobile:mobile,hasTouch:mobile,
            reducedMotion:mobile?'reduce':'no-preference'
        });
        const page=await context.newPage();
        const errors=[];
        page.on('pageerror',error=>errors.push(String(error)));
        page.on('console',line=>{if(line.type()==='error')errors.push(line.text())});
        page.on('request',request=>{if(!/^(file|data):/.test(request.url()))errors.push('external request')});
        await page.goto(pathToFileURL(path.resolve(source)).href);
        await page.waitForSelector('body[data-view]');
        const ages=await page.locator('#ageA option').evaluateAll(opts=>opts.map(o=>o.value));
        const failed=await page.evaluate(()=>JSON.parse(document.getElementById('data').textContent)
            .filter(r=>r.arm_errors).map(r=>[String(r.age),r.sex]));
        assert.equal(Boolean(failed.length),Boolean(diagnostic),'unexpected measurement status');
        assert(ages.length>=2);
        const poses=await page.evaluate(()=>Object.keys(JSON.parse(document.getElementById('data').textContent)[0].views));
        assert.deepEqual(poses,poses.length===2?['stand','raised']:['stand','raised','calipers']);
        assert.equal(await page.locator('#pose button').count(),poses.length);
        assert.equal(Number(await page.locator('#frames').textContent()),ages.length*2*poses.length*4);
        const expected={A:[ages[0],'female'],B:[ages.at(-1),'male'],pose:'stand',angle:0,scale:0};
        let checks=0;
        const verify=async()=>{
            const target=[expected.A.join('-'),expected.B.join('-'),expected.pose,expected.angle,expected.scale].join('_');
            await page.waitForFunction(key=>document.body.dataset.view===key,target);
            const check=await page.evaluate(p=>{
                const all=selector=>Array.from(document.querySelectorAll(selector));
                const source=JSON.parse(document.getElementById('data').textContent);
                const images=all('.stage img');
                const values=all('.vals strong');
                const differences=all('.vals span');
                const angles=all('.angles strong');
                const tapes=all('.tape');
                const areas=all('.areas');
                const contacts=all('.contact:not(.surface)');
                const missing=all('figure .unavailable');
                const gaps=all('.gap');
                const surfaces=all('.surface');
                const pair=[p.A,p.B].map(([age,sex])=>source.find(r=>r.age===Number(age)&&r.sex===sex));
                const views=pair.map(r=>r.views[p.pose]);
                const sourceText=document.getElementById('source').textContent;
                const poseName={stand:'standing',raised:'arms raised',calipers:'calipers'}[p.pose];
                const widths=images.map(img=>img.getBoundingClientRect().width);
                const ratio=widths[0]/widths[1];
                const margin=Math.abs(ratio-(p.scale?1:views[0].field_m/views[1].field_m));
                const floors=all('.line').map(l=>l.getBoundingClientRect().top);
                const keys=['head','shoulders','trunk','leg','arm_circumference','arm_depth'];
                const incomplete=source.filter(r=>r.arm_errors);
                const warning=document.getElementById('incomplete');
                return {
                    images:images.length===2 && images.every((im,i)=>im.complete && im.naturalWidth===610 &&
                        im.naturalHeight===704 && im.src==='data:image/png;base64,'+views[i].images[p.angle] &&
                        im.alt.endsWith(', '+poseName) && sourceText.includes(views[i].sha256)),
                    posture:all('#pose button[aria-pressed=true]').length===1 &&
                        all('#pose button')[Object.keys(pair[0].views).indexOf(p.pose)].getAttribute('aria-pressed')==='true',
                    width:document.documentElement.scrollWidth<=window.innerWidth,
                    ratio:margin<.006, floor:Math.abs(floors[0]-floors[1])<1,
                    screen:document.getElementById('failure').hidden,
                    finite:!/(NaN|undefined|Infinity)/.test(document.querySelector('main').innerText),
                    complete:warning.hidden===!incomplete.length&&incomplete.every(r=>
                        warning.textContent.includes(r.age+' years, '+r.sex)),
                    missing:missing.length===2 && missing.every((v,i)=>{
                        const issues=pair[i].arm_errors??{};
                        const names={bind:'bind',stand:'standing',raised:'arms raised',calipers:'calipers'};
                        const lines=Object.entries(issues).flatMap(([pose,sides])=>Object.values(sides)
                            .flatMap(group=>Object.entries(group).map(([key,reason])=>[key,reason,names[pose]])));
                        const groups=Array.from(v.children);
                        return v.hidden===!lines.length && groups.length===new Set(lines.map(x=>x[1])).size &&
                            lines.every(([key,reason,pose])=>{
                                const group=groups.find(g=>g.querySelector('b').textContent.toLowerCase()===reason);
                                const name=key==='arm_depth'?'Depth':'Tape';
                                return group && Array.from(group.querySelectorAll('p')).some(line=>
                                    line.textContent.startsWith(name+' missing')&&line.textContent.includes(pose));
                            }) && v.scrollWidth<=v.clientWidth;
                    }),
                    contacts:contacts.length===2 && contacts.every((v,i)=>{
                        const r=pair[i];
                        const names={bind:'bind',stand:'standing',raised:'arms raised',calipers:'calipers'};
                        const groups=Object.keys(names).flatMap(pose=>['left','right']
                            .filter(side=>r.arm_axis_faces[pose][side].length).map(side=>[pose,side]));
                        const shafts=Array.from(v.querySelectorAll('.shaft'));
                        if(r.pass_arm_axes!==(!groups.length&&!r.arm_errors) ||
                            v.hidden!==!groups.length || shafts.length!==groups.length)return false;
                        if(v.hidden)return !v.textContent;
                        return v.scrollWidth<=v.clientWidth && v.firstElementChild.textContent==='Arm axis meets skin' &&
                            shafts.every((shaft,j)=>{
                                const [pose,side]=groups[j];
                                const {length_m,hits:raw}=r.arm_axis_contacts[pose][side];
                                const hits=[...raw].sort((a,b)=>
                                    (a.from_shoulder_m?.[0]??Infinity)-(b.from_shoulder_m?.[0]??Infinity));
                                const title=shaft.querySelector('b').textContent.toLowerCase();
                                const readings=hits.map(hit=>hit.kind==='unresolved'?'location unknown':
                                    hit.from_shoulder_m.slice(0,hit.kind==='point'?1:2)
                                        .map(x=>(x*1000).toFixed(1)).join('–')+' mm');
                                const rail=shaft.querySelector('.rail');
                                const marks=Array.from(rail.children);
                                const located=hits.filter(hit=>hit.from_shoulder_m);
                                let caption=readings.join(', ')+(located.length?' from shoulder':'');
                                if(hits.length===2&&hits.every(h=>h.kind==='point')){
                                    const gap=(hits[1].from_shoulder_m[0]-hits[0].from_shoulder_m[0])*1000;
                                    caption+=gap===0?' · Same position on two faces':
                                        ' · '+(gap<.1?'Under 0.1':gap.toFixed(1))+' mm apart';
                                }
                                return title===names[pose]+' · '+side+' arm' &&
                                    shaft.lastElementChild.textContent===caption &&
                                    rail.clientWidth>0 && marks.length===located.length && marks.every((mark,k)=>{
                                        const [a,b]=located[k].from_shoulder_m;
                                        const offset=100*mark.offsetLeft/rail.clientWidth;
                                        const width=100*mark.offsetWidth/rail.clientWidth;
                                        const pixel=100/rail.clientWidth;
                                        return Math.abs(offset-100*a/length_m)<=pixel &&
                                            Math.abs(width-Math.max(2*pixel,100*(b-a)/length_m))<=pixel;
                                    });
                            });
                    }),
                    gaps:gaps.length===2 && gaps.every((v,i)=>{
                        const m=pair[i].surface_windows[p.pose].lateral;
                        const expected=p.pose==='raised'?['Lower arms to measure']:
                            ['Left '+(1000*m.left.gap_m).toFixed(2)+' mm',
                             'Right '+(1000*m.right.gap_m).toFixed(2)+' mm'];
                        const readings=Array.from(v.querySelectorAll('span'));
                        return v.scrollWidth<=v.clientWidth && readings.length===expected.length &&
                            readings.every((span,j)=>span.textContent===expected[j]);
                    }),
                    surfaces:surfaces.length===2 && surfaces.every((v,i)=>{
                        const names={bind:'bind',stand:'standing',raised:'arms raised',calipers:'calipers'};
                        const failed=Object.entries(pair[i].surface_windows).filter(([,m])=>!m.clear);
                        return v.hidden===pair[i].pass_surface_windows &&
                            v.textContent===(failed.length?'Surface check failed · '+
                                failed.map(([k])=>names[k]).join(', '):'');
                    }),
                    rings:document.getElementById('ringHeading').textContent==='Mid-arm area · '+poseName &&
                      all('#rings tr').length===4 && all('#rings tr').every((row,i)=>{
                        const r=pair[i>>1],side=i%2?'right':'left';
                        const base=r.upper_arm_area_m2.bind[side], area=r.upper_arm_area_m2[p.pose][side];
                        const trace=r.upper_arm_bind_ring[side]?.poses[p.pose];
                        const share=value=>value===undefined||!base?'—':(value/base*100).toFixed(1)+'%';
                        const shift=trace && Math.max(-trace.axial_range_m[0],trace.axial_range_m[1]);
                        const expected=[(i<2?'A':'B')+' · '+side,share(area),
                            share(trace?.signed_projected_area_m2),trace?(shift*1000).toFixed(2)+' mm':'—'];
                        return row.cells.length===4 && expected.every((cell,j)=>row.cells[j].textContent===cell);
                    }),
                    areas:areas.length===2 && areas.every((v,i)=>{
                        const data=pair[i].upper_arm_area_m2;
                        const rows=Array.from(v.querySelectorAll('div'));
                        return v.scrollWidth<=v.clientWidth && rows.length===2 && rows.every((row,j)=>{
                            const side=j?'right':'left';
                            const base=data.bind[side], area=data[p.pose][side];
                            const value=row.querySelector('strong'), share=row.querySelector('span');
                            const a=value.getBoundingClientRect(), b=share.getBoundingClientRect();
                            return row.firstChild.textContent.toLowerCase()===side &&
                                value.textContent===(area===undefined?'—':(10000*area).toFixed(1)+' cm²') &&
                                share.textContent===(area===undefined?'Unavailable':base===undefined?'No bind cut':
                                    (100*area/base).toFixed(1)+'% of bind') &&
                                (b.top>=a.bottom || b.left>=a.right+3);
                        });
                    }),
                    tapes:tapes.length===2 && tapes.every((v,i)=>{
                        const r=pair[i],length=r.upper_arm_tape_m[p.pose].right;
                        const base=r.arm_by_pose_m.stand.arm_circumference;
                        const diff=1000*(length-base);
                        const note=length===undefined?'Unavailable':base===null?'No standing tape':
                            p.pose==='stand'?'Standing':(diff>0?'+':'')+diff.toFixed(1)+' mm vs standing';
                        const title=v.querySelector('b').getBoundingClientRect();
                        const value=v.querySelector('strong').getBoundingClientRect();
                        return (value.top>=title.bottom || value.left>=title.right+4) &&
                            v.querySelector('strong').textContent===(length===undefined?'—':(100*length).toFixed(1)+' cm') &&
                            v.querySelector('span').textContent===note && v.scrollWidth<=v.clientWidth;
                    }),
                    edges:angles.length===4 && angles.every((v,j)=>{
                        const name=j%2?'pelvis':'axilla';
                        return v.textContent===pair[Math.floor(j/2)].edges[p.pose][name].max_deg.toFixed(1)+'°';
                    }),
                    residuals:differences.length===12 && differences.every((v,j)=>{
                        const key=keys[Math.floor(j/2)];
                        const diff=pair[j%2].residual[key];
                        return v.textContent===(diff===null?'Unavailable':
                            (diff<0?'−':'+')+(100*Math.abs(diff)).toFixed(2)+' pp');
                    }),
                    numbers:values.length===12 && values.every((v,j)=>{
                        const key=keys[Math.floor(j/2)];
                        const amount=pair[j%2].ratio[key];
                        const track=all('.track')[j];
                        const cell=all('#values tr')[Math.floor(j/2)].children[1+2*(j%2)];
                        return Boolean(track.querySelector('em')) &&
                            Boolean(track.querySelector('i'))===(amount!==null) &&
                            (cell.textContent==='—')===(amount===null) &&
                            v.textContent===(amount===null?'—':(100*amount).toFixed(1)+'%');
                    })
                };
            },expected);
            assert(Object.values(check).every(Boolean),target+' '+JSON.stringify(check));
            checks++;
        };
        const shot=async label=>page.screenshot({path:path.join(output,name+'-'+label+'.png'),fullPage:true});
        const press=async(id,index)=>{
            const button=page.locator('#'+id+' button').nth(index);
            if(mobile)await button.tap();else await button.click();
            expected[id]=id==='pose'?poses[index]:index;
        };
        await verify();
        await shot('initial');
        if(failed.length){
            for(const [age,sex] of failed){
                await page.selectOption('#ageA',age);
                await page.selectOption('#sexA',sex);
                expected.A=[age,sex];
                for(const pose of poses.keys()){
                    await press('pose',pose);
                    await verify();
                }
            }
            await shot('missing');
        }
        await press('scale',1);
        await press('pose',1);
        await verify();
        await shot('raised');
        if(poses.includes('calipers')){
            await press('pose',2);
            await verify();
            await shot('calipers');
        }
        await press('angle',1);
        await press('scale',0);
        await verify();
        if (!mobile) {
            for(const age of ages)for(const sex of ['female','male']){
                await page.selectOption('#ageA',age);
                await page.selectOption('#sexA',sex);
                expected.A=[age,sex];
                for(const pose of poses.keys()){
                    await press('pose',pose);
                    for(let side=0;side<4;side++){
                        await press('angle',side);
                        await verify();
                    }
                }
            }
        }
        await page.selectOption('#ageB',ages[0]);
        await page.selectOption('#sexB','female');
        expected.B=[ages[0],'female'];
        await verify();
        await page.locator('summary').click();
        await shot('detail');
        assert.equal(await page.locator('#values tr').count(),6);
        const [download]=await Promise.all([page.waitForEvent('download'),page.locator('#download').click()]);
        assert.equal(download.suggestedFilename(),'frankenpeople-growth.json');
        let text='';
        for await(const chunk of await download.createReadStream())text+=chunk.toString('utf8');
        const saved=JSON.parse(text);
        assert.equal(saved.length,2*ages.length);
        assert.deepEqual(saved,await page.evaluate(()=>{
            const fits=JSON.parse(document.getElementById('data').textContent);
            for(const r of fits)for(const record of Object.values(r.views))delete record.images;
            return fits;
        }));
        for(const fit of saved){
            assert.deepEqual(Object.keys(fit.views),poses);
            for(const pose of poses){
                assert.deepEqual(fit.views[pose].cameras,fit.views.stand.cameras);
                assert.match(fit.views[pose].renderer_sha256,/^[a-f0-9]{64}$/);
                assert.equal(fit.views[pose].renderer_sha256,saved[0].views.stand.renderer_sha256);
            }
            assert.deepEqual(Object.keys(fit.arm_axis_faces).sort(),['bind','calipers','raised','stand']);
            assert.deepEqual(Object.keys(fit.surface_windows).sort(),['bind','calipers','raised','stand']);
            for(const [pose,detail] of Object.entries(fit.surface_windows)){
                const sides=['stand','calipers'].includes(pose)?['left','right']:[];
                assert.deepEqual(Object.keys(detail.lateral).sort(),sides);
                const validFace=id=>Number.isSafeInteger(id)&&id>=0&&id<fit.fit.triangles;
                for(const g of Object.values(detail.lateral)){
                    assert(Number.isFinite(g.gap_m)&&g.projected_pairs>0);
                    assert(g.faces.length===2&&g.faces.every(validFace));
                }
                for(const window of Object.values(detail.windows)){
                    assert.equal(window.examples.length,Math.min(4,window.count));
                    for(const pair of window.examples)assert(pair.length===2&&pair.every(validFace));
                }
                assert.equal(detail.clear,detail.contact_pairs===0&&
                    Object.values(detail.lateral).every(g=>g.gap_m>0));
            }
            assert.equal(fit.pass_surface_windows,Object.values(fit.surface_windows).every(s=>s.clear));
            assert.deepEqual(Object.keys(fit.arm_axis_contacts).sort(),Object.keys(fit.arm_axis_faces).sort());
            for(const [pose,contact] of Object.entries(fit.arm_axis_faces)){
                assert.deepEqual(Object.keys(contact).sort(),['left','right']);
                assert.deepEqual(Object.keys(fit.arm_axis_contacts[pose]).sort(),['left','right']);
                for(const [side,group] of Object.entries(contact)){
                    assert(group.every(face=>Number.isSafeInteger(face) && face>=0 && face<fit.fit.triangles));
                    const {length_m,hits}=fit.arm_axis_contacts[pose][side];
                    assert(Number.isFinite(length_m) && length_m>0);
                    assert.deepEqual(hits.map(h=>h.face),group);
                    for(const hit of hits){
                        assert.equal(fit.pass_arm_axes,false);
                        if(hit.kind==='unresolved'){
                            assert.equal(hit.from_shoulder_m,null);
                            continue;
                        }
                        assert.equal(hit.from_shoulder_m.length,2);
                        const [a,b]=hit.from_shoulder_m;
                        assert(Number.isFinite(a)&&Number.isFinite(b)&&a>=0&&a<=b&&b<=length_m);
                        assert.equal(hit.kind,a===b?'point':'overlap');
                    }
                }
            }
            assert.deepEqual(Object.keys(fit.upper_arm_tape_m).sort(),['bind','calipers','raised','stand']);
            assert.deepEqual(Object.keys(fit.upper_arm_area_m2).sort(),['bind','calipers','raised','stand']);
            assert.deepEqual(Object.keys(fit.upper_arm_bind_ring).sort(),Object.keys(fit.upper_arm_area_m2.bind).sort());
            for(const [side,ring] of Object.entries(fit.upper_arm_bind_ring)){
                assert(ring.edges.length>=3);
                for(const [a,b,t] of ring.edges){
                    for(const i of [a,b])assert(Number.isInteger(i) && i>=0 && i<fit.fit.vertices);
                    assert(a!==b && t>=0 && t<=1);
                }
                assert.deepEqual(Object.keys(ring.poses).sort(),['bind','calipers','raised','stand']);
                const bind=ring.poses.bind;
                assert(Math.abs(bind.signed_projected_area_m2-fit.upper_arm_area_m2.bind[side])<1.e-12);
                assert(bind.axial_range_m.every(x=>Math.abs(x)<1.e-12));
                for(const trace of Object.values(ring.poses)){
                    const [lo,hi]=trace.axial_range_m;
                    assert(Number.isFinite(lo) && Number.isFinite(hi) && lo<=hi);
                    assert(Number.isFinite(trace.signed_projected_area_m2) && trace.length_m>0);
                }
            }
            assert.deepEqual(Object.keys(fit.pose_weights).sort(),['calipers','raised','stand']);
            for(const weights of Object.values(fit.pose_weights))
                assert(Object.entries(weights).every(([name,value])=>name && Number.isFinite(value)));
            for(const [pose,pair] of Object.entries(fit.upper_arm_tape_m)){
                const areas=fit.upper_arm_area_m2[pose];
                assert.deepEqual(Object.keys(areas).sort(),Object.keys(pair).sort());
                for(const side of ['left','right']){
                    const error=fit.arm_errors?.[pose]?.[side]?.arm_circumference;
                    if(error){
                        assert(!Object.hasOwn(pair,side) && !Object.hasOwn(fit.arm_axis_clearance_m[pose],side));
                    }else{
                        assert(pair[side]>0 && fit.arm_axis_clearance_m[pose][side]>0);
                        assert(areas[side]>0 && 4*Math.PI*areas[side]<=pair[side]**2);
                    }
                }
            }
            for(const field of ['arm_circumference','arm_depth']){
                const missing=Boolean(fit.arm_errors?.calipers?.right?.[field]);
                for(const table of [fit.measured_m,fit.ratio,fit.residual]){
                    if(missing)assert.equal(table[field],null);
                    else assert(Number.isFinite(table[field]));
                }
            }
            assert.equal(fit.upper_arm_tape_m.calipers.right??null,fit.measured_m.arm_circumference);
            assert.equal(Object.keys(fit.residual).length,6);
            assert.equal(Object.keys(fit.reference.n).length,7);
            assert(Object.values(fit.reference.n).every(n=>Number.isSafeInteger(n) && n>0));
        }
        if(mobile){
            for(const [width,height] of [[320,640],[844,390]]){
                await page.setViewportSize({width,height});
                await verify();
                await shot(String(width));
                for(const pose of poses.keys()){
                    await press('pose',pose);
                    await verify();
                }
            }
        }
        assert.deepEqual(errors,[]);
        results.push({name,checks,ages:ages.length,poses,downloaded:saved.length,failed,errors,version:browser.version()});
        console.log(JSON.stringify(results.at(-1)));
        await context.close();
    }
} finally {await browser.close()}
await writeFile(path.join(output,'checks.json'),JSON.stringify(results),{flag:'wx'});
