#!/usr/bin/env node
/** Serve the local body editor, show people live, or photograph a single GLB or diagnostic OBJ with FrankenThreeD. */
import {spawnSync} from 'node:child_process';
import http from 'node:http';
import {readFile, stat, mkdir, writeFile,realpath} from 'node:fs/promises';
import {createRequire} from 'node:module';
import path from 'node:path';
import {fileURLToPath} from 'node:url';
import {parseArgs} from 'node:util';
import {createHash} from 'node:crypto';

const repo=fileURLToPath(new URL('../',import.meta.url));
const f3d=path.resolve(process.env.FRANKEN_THREED || path.join(repo,'../franken_threed'));
const {values:opt,positionals:args}=parseArgs({allowPositionals:true,options:{
  capture:{type:'string'},shots:{type:'string'},width:{type:'string'},height:{type:'string'},'match-head':{type:'string'},
  'record-gain':{type:'boolean'},linear:{type:'boolean'},'cornea-key':{type:'boolean'},'live-sampling':{type:'boolean'},'hide-scalp-hair':{type:'boolean'},
  'body-focus-z-m':{type:'string'},'body-midline':{type:'boolean'},clay:{type:'boolean'},'true-hair':{type:'boolean'},
  'flat-iris':{type:'boolean'},'aperture-mm':{type:'string'},'focus-m':{type:'string'},
  preset:{type:'string',default:'studio'},forward:{type:'boolean'},help:{type:'boolean'},
  staging:{type:'string'},photo:{type:'string'},bounce:{type:'string'},turn:{type:'string'},'turn-rate':{type:'string'},film:{type:'string'},shutter:{type:'string'},camera:{type:'string'},light:{type:'string'},stage:{type:'string',default:'on'},forms:{type:'string'},pair:{type:'string'},'allow-missing':{type:'boolean'}
}});
const editing=opt.forms!==undefined;
if (opt.help || (editing ? !opt.forms || args.length || opt.capture || opt.shots : !args.length || opt.capture && args.length!==1 || opt.pair!==undefined)) {
  console.log('node scripts/studio.mjs PERSON.glb... serves a live view. Drag to turn, scroll to zoom, and use the bar to choose a person, camera, time and light. Photograph saves the view as a still.');
  console.log('node scripts/studio.mjs person.glb [--preset studio|cinematic|parity] [--capture NEW_DIR --shots body,face:45,hand:15:12] [--width W --height H]');
  console.log('--clay shows the same posed geometry in matte grey, with hair, colour maps and bump detail off.');
  console.log('Shoulder, elbow, knee, hand, thumb and fingertip views accept .L or .R, for example shoulder.R:150:10:1.25. The default is left.');
  console.log('A capture fails when shadows, environment light or skin scattering were asked for and did not run. --allow-missing accepts that.');
  console.log('--photo 512 sums that many frames, each with one shadowed lamp, into a still. Real lamp sizes, lens blur and clean hair take seconds. --turn 180 walks the lamps around to light a back.');
  console.log('--aperture-mm 2.4 sets the lens opening diameter (default 7 mm). --focus-m 0.35 fixes focus at that distance from the lens in metres. With --photo. Omit the distance to follow the subject.');
  console.log('--camera auto finishes a photograph as a lens and a sensor do, with glare, darker corners and noise, at the sensitivity that suits the light. --camera 1600 sets one. Leave it out to look for faults.');
  console.log('--linear also saves the light before tone mapping as a float32 RGBA file beside each still.');
  console.log('--match-head FIRST/capture.json with --capture NEW_DIR repeats head stills at time zero or a head film made with --shutter 0. Keep the original portrait PNGs beside the JSON.');
  console.log('--record-gain reads the global automatic exposure after each live studio capture. Use --capture without --photo or --forward.');
  console.log('--live-sampling draws a capture at the live viewer’s canvas size, then saves it at the requested width and height.');
  console.log('--hide-scalp-hair omits the scalp strands from a head capture. Keep the brows, lashes, skin tint and framing for comparison.');
  console.log('--true-hair draws brows and lashes of a live picture at their true width, where thin ones break into dots. Use it to compare.');
  console.log('iris.L and iris.R follow the left and right eye joints. iris keeps the original left crop.');
  console.log('--cornea-key isolates the first lamp on a black cornea for measurements. Use --linear --bounce 0 with iris shots.');
  console.log('--flat-iris keeps the exported eye map fixed to compare with the view through the cornea.');
  console.log('More frames hold light that skin, floor and wall have reflected once: twice as many for a still, half as many for each picture of a film. --bounce 0 leaves it out.');
  console.log('--turn-rate DEG_PER_S rotates the lamps from --turn as scene time advances, including the open shutter. Requires --photo.');
  console.log('--film 24 [--shutter 180] saves the motion at 24 frames per second. Each shot is a place for the camera at its time in seconds. One shot runs to the end of the clip.');
  console.log('A whole body stands in a lit studio with a floor. --stage off leaves a plain background.');
  console.log('--body-focus-z-m=Z reuses a body capture’s focus depth in glTF metres before root travel.');
  console.log('--body-midline keeps a body capture centred on glTF X = 0 before root travel.');
  console.log('Shots use view[:azimuth:elevation:seconds:scale:fov:roll]. Angles are in degrees. Without a fov a face is taken from 1.5 m.');
  console.log('node scripts/studio.mjs --forms PATH_TO_WEB_BINDINGS [--pair short,tall] [--light daylight|window|rim|overcast|softbox|portrait]');
  process.exit(opt.help?0:2);
}
let matched;
if(opt['match-head']!==undefined){
  const {matchHead}=await import('./match_head.mjs');
  matched=await matchHead(opt,args[0]);
  Object.assign(opt,matched.options);
}
const depth=opt['body-focus-z-m'];
const bodyCapture=opt.capture && (opt.shots??'body').split(',').some(s=>s.split(':')[0]==='body');
if(opt.clay && editing)throw Error('--clay needs a model file');
if(opt['flat-iris'] && (editing||opt.clay||opt['cornea-key']))throw Error('--flat-iris needs a colour model');
if(opt['body-midline'] && !bodyCapture)throw Error('Expected --body-midline with a body capture');
if(depth!==undefined && (!bodyCapture || !depth.trim() || !Number.isFinite(Number(depth))))
  throw Error('Expected --body-focus-z-m with a finite depth in metres and a body capture');
if(opt.photo!==undefined && !(Number.isInteger(+opt.photo) && +opt.photo>=16 && +opt.photo<=16384))throw Error('Expected --photo with 16 to 16384 frames');
if(opt.photo!==undefined && (editing || opt.preset!=='studio' || opt.staging!==undefined))throw Error('--photo needs the studio preset and stages its own shadows');
if(opt.linear && (!opt.capture || !opt.photo || opt.film))throw Error('--linear requires stills with --capture and --photo');
if(opt['cornea-key'] && (!opt.linear || opt.clay || opt.bounce!=='0' ||
  !opt.shots?.split(',').every(s=>['iris','iris.L','iris.R'].includes(s.split(':')[0]))))
  throw Error('--cornea-key needs --linear, --bounce 0 and iris shots on the original materials');
const lensOptions=new URLSearchParams();
for(const key of ['aperture-mm','focus-m']){
  if(opt[key]===undefined)continue;
  const value=Number(opt[key]);
  if(!opt.photo || !(value>0 && Number.isFinite(value) && Number.isFinite(1/value)))
    throw Error('--'+key+' takes a positive finite number and needs --photo');
  lensOptions.set(key,String(value));
}
if(opt.bounce!==undefined && !(opt.photo && Number.isInteger(+opt.bounce) && +opt.bounce>=0 && +opt.bounce<=16384))throw Error('--bounce takes 0 to 16384 frames and needs --photo');
if(opt.camera!==undefined && !(opt.photo && !opt.clay && !opt['cornea-key'] && (opt.camera==='auto' || +opt.camera>=25 && +opt.camera<=409600)))
  throw Error('--camera takes auto or a sensitivity from 25 to 409600. It needs --photo and the original materials');
if(opt['record-gain']&&(!opt.capture||opt.photo!==undefined||opt.forward||opt.preset!=='studio'))
  throw Error('--record-gain needs --capture with the studio preset and no --photo or --forward');
if(opt['live-sampling'] && (!opt.capture || opt.photo || opt.preset==='parity'))
  throw Error('--live-sampling needs --capture with the studio or cinematic preset and no --photo');
if(opt['hide-scalp-hair'] && (!opt.capture || opt.photo || opt.clay || opt['true-hair'] || editing))
  throw Error('--hide-scalp-hair needs --capture on a live head with the original materials and separate fine hair');
if(opt['true-hair'] && (opt.photo || opt.clay || editing))throw Error('--true-hair is for live pictures. A photograph always draws hair at its true width');
if(opt.turn!==undefined && !(opt.photo && Number.isFinite(+opt.turn)))throw Error('--turn takes degrees and needs --photo');
if(opt['turn-rate']!==undefined && (!opt.photo || !opt['turn-rate'].trim() ||
    !Number.isFinite(+opt['turn-rate'])))throw Error('--turn-rate takes degrees per second and needs --photo');
if(opt.film!==undefined && (!opt.capture || !(+opt.film>=1 && +opt.film<=240)))throw Error('Expected --film with 1 to 240 frames per second and --capture');
if(opt.shutter!==undefined && !(opt.film && opt.photo && +opt.shutter>=0 && +opt.shutter<=360))throw Error('--shutter takes 0 to 360 degrees and needs --film and --photo');
opt.staging??=editing||opt.photo?'none':'full';
opt.light??=editing?'window':opt.capture||opt.photo?'daylight':undefined;
if(!['studio','cinematic','parity'].includes(opt.preset))throw Error('Unknown visual preset');
if(!['full','none','ground','shadows'].includes(opt.staging))throw Error('Unknown staging');
if(!['on','off'].includes(opt.stage))throw Error('Unknown stage');
if(opt.light!==undefined&&!['daylight','window','rim','overcast','softbox','portrait','headshot'].includes(opt.light))throw Error('Unknown light');
const forms=['adult','woman','short','tall','muscular'];
if(opt.pair!==undefined && (opt.pair.split(',').length!==2 || !opt.pair.split(',').every(name=>forms.includes(name))))
  throw Error('Expected two comma-separated forms from '+forms.join(', ')+'.');
const sources=[
  ['/three/build/',path.join(f3d,'upstream/three.js/build')],
  ['/three/examples/jsm/',path.join(f3d,'upstream/three.js/examples/jsm')],
  ['/ingest/',path.join(f3d,'tools/ingest')],
  ['/runtime/',path.join(f3d,'out/browser-probe')]
];
const routes=new Map([['/',path.join(repo,editing?'web/forms.html':'web/studio.html')]]);
const pages = ['scene.mjs','studio.mjs','exposure.mjs','fine_hair.mjs','envelope.mjs','bounce.mjs','skin.mjs','fibre.mjs','camera.mjs','cornea.mjs'];
if(editing){
  routes.set('/portrait',path.join(repo,'web/studio.html'));
  pages.push('forms.mjs','forms.css','forms_worker.mjs','forms_view.mjs','morphs.mjs');
}
for (const name of pages) {
  routes.set('/'+name,path.join(repo,'web',name));
}
if(editing){
  const root=await realpath(opt.forms);
  for (const name of ['fp_wasm.js','fp_wasm_bg.wasm']){
    const file=await realpath(path.join(root,name));
    if (path.dirname(file)!==root || !(await stat(file)).isFile()) throw Error('Expected wasm-bindgen --target web output');
    routes.set('/'+name,file);
  }
}else{
  for(const [i,arg] of args.entries()){
    const person=path.resolve(arg);
    if (!/\.(glb|obj)$/i.test(person) || !(await stat(person)).isFile()) throw Error('Expected a local .glb or .obj');
    routes.set('/person'+(i||''),person);
  }
}
async function resolveResource(url){
  if(routes.has(url))return routes.get(url);
  for(const [prefix,root] of sources) {
    if(!url.startsWith(prefix) || !/\.(?:m?js|wasm)$/.test(url)) continue;
    const full=await realpath(path.resolve(root,url.slice(prefix.length)));
    if(full.startsWith((await realpath(root))+path.sep))return full;
  }
  throw Error('Unknown resource');
}
const types={'.html':'text/html; charset=UTF-8','.js':'text/javascript','.mjs':'text/javascript','.css':'text/css',
  '.wasm':'application/wasm','.obj':'text/plain','.glb':'model/gltf-binary'};
const sha=b=>createHash('sha256').update(b).digest('hex');
const hashes=new Map();
const server=http.createServer(async(req,res)=>{
  try {
    if(req.method!=='GET' || req.headers.host!==server.address().address+':'+server.address().port ||
        !['none','same-origin',undefined].includes(req.headers['sec-fetch-site']))throw Error('Local requests only');
    const key=new URL(req.url,'http://127.0.0.1').pathname;
    const file=await resolveResource(key);
    const data=await readFile(file);
    const digest=sha(data);
    // A replacement camera must see the same person, renderer and shaders.
    if(opt.capture && hashes.has(key) && hashes.get(key)!==digest)throw Error('Capture input changed');
    hashes.set(key,digest);
    res.writeHead(200,{'Content-Type':types[path.extname(file).toLowerCase()],'Cache-Control':'no-store',
       'Cross-Origin-Resource-Policy':'same-origin','X-Content-Type-Options':'nosniff',
       'Content-Security-Policy':"default-src 'self'; script-src 'self' 'unsafe-inline' 'wasm-unsafe-eval'; img-src 'self' data: blob:; connect-src 'self' blob: data:; style-src 'self' 'unsafe-inline'; frame-ancestors 'none'; object-src 'none'"});
    res.end(data);
  }catch{res.writeHead(404);res.end();}
});
await new Promise(resolve=>server.listen(0,'127.0.0.1',resolve));
/** Turn the numbered frames into a video and count what arrived in it. */
function encode({fps,count},folder){
  const command=['ffmpeg','-n','-loglevel','error','-framerate',String(fps),'-i','%05d.png',
    '-vf','crop=trunc(iw/2)*2:trunc(ih/2)*2,scale=out_color_matrix=bt709:out_range=tv,format=yuv420p',
    '-c:v','libx264','-crf','14','-preset','slow','-colorspace','bt709','-color_primaries','bt709','-color_trc','iec61966-2-1',
    '-movflags','+faststart','film.mp4'];
  const run=args=>spawnSync(args[0],args.slice(1),{cwd:folder,encoding:'utf8'});
  const made=run(command);
  if(made.error?.code==='ENOENT'){
    console.error('The frames are saved. Install ffmpeg for a video.');
    return {command,video:null};
  }
  if(made.status)throw Error('ffmpeg failed: '+made.stderr);
  const held=Number(run(['ffprobe','-v','error','-count_packets','-select_streams','v','-show_entries','stream=nb_read_packets',
    '-of','csv=p=0','film.mp4']).stdout);
  if(held!==count)throw Error('The video holds '+held+' of '+count+' frames');
  return {command,video:'film.mp4'};
}
const url='http://127.0.0.1:'+server.address().port+'/?preset='+opt.preset+
  (lensOptions.size?'&'+lensOptions:'')+
  (opt['turn-rate']!==undefined?'&turn-rate='+encodeURIComponent(opt['turn-rate']):'')+
  (opt['cornea-key']?'&cornea-key':'')+
  (opt['flat-iris']?'&flat-iris':'')+
  (opt['live-sampling']?'&live-sampling':'')+
  (opt['hide-scalp-hair']?'&hide-scalp-hair':'')+
  (opt['true-hair']?'&true-hair':'')+
  (opt.clay?'&clay':'')+
  '&staging='+opt.staging+(opt.light?'&light='+opt.light:'')+'&stage='+opt.stage+(opt.forward?'&forward':'')+(opt.photo?'&photo='+opt.photo+'&bounce='+(opt.bounce??Math.min(16384,Math.ceil(opt.photo*(opt.film?.5:2))))+'&turn='+encodeURIComponent(opt.turn??0)+(opt.camera?'&camera='+(opt.camera==='auto'?0:+opt.camera):''):'')+(opt.pair?'&pair='+opt.pair:'')
  +(opt.capture&&opt.shots?'&view='+encodeURIComponent(opt.shots.split(/[,:]/,1)[0]):'')
  +(editing||opt.capture?'':'&live='+encodeURIComponent(args.map(a=>path.basename(a).replace(/\.\w+$/,'')).join('/')));
if (!opt.capture)console.log(url);
else {
  let browser;
  try {
    const require=createRequire(path.join(repo,'out/vis/package.json'));
    const {chromium}=require('playwright-core');
    const viewport={width:Number(opt.width??960),height:Number(opt.height??960)};
    const output=path.resolve(opt.capture);
    await mkdir(output,{recursive:false});
    const meter=opt['record-gain']?await import('./record_gain.mjs'):null;
    const warnings=[];
    async function startCamera(){
      browser=await chromium.launch({executablePath:process.env.CHROMIUM_PATH??'/Applications/Google Chrome.app/Contents/MacOS/Google Chrome',headless:true,args:['--enable-unsafe-webgpu','--enable-features=WebGPU','--no-first-run','--mute-audio']});
      const page=await browser.newPage({viewport,deviceScaleFactor:1});
      if(meter)await page.addInitScript(meter.watchMeter,new URL(url).origin);
      page.on('pageerror',err=>{warnings.push(err.message);console.error(err.message);});
      page.on('response',r=>{if (r.status()>=400)console.error(r.status(),new URL(r.url()).pathname);});
      page.on('console',msg=>{if(['warning','error'].includes(msg.type())){warnings.push(msg.text());console.error(msg.text().slice(0,600));}});
      await page.goto(url,{waitUntil:'domcontentloaded'});
      await page.waitForFunction(()=>window.study || window.studyError,null,{timeout:opt.photo?300000:45000});
      const error=await page.evaluate(()=>window.studyError);
      if(error)throw Error(error);
      return page;
    }
    let page=await startCamera();
    const version=browser.version();
    const shots=[],views=matched?.views??(opt.shots??(opt.film?'body':'body,face,face:45,face:90')).split(',').map(spec=>{
      const [view,a,e,t,s,f,r,...extra]=spec.split(':');
      const shot={view,azimuth:Number(a??0),elevation:Number(e??0),time:Number(t??0),
        scale:Number(s??1),roll:Number(r??0)};
      if(f!==undefined)shot.fov=Number(f);
      if(extra.length || !Object.values(shot).slice(1).every(Number.isFinite)
        || shot.fov<1 || shot.fov>120 || shot.scale<=0) throw Error('Invalid shot '+spec);
      if(view==='body' && depth!==undefined)shot.bodyFocusZM=Number(depth);
      if(view==='body' && opt['body-midline'])shot.bodyMidline=true;
      return shot;
    });
    let frames=views,film;
    if(opt.film){
      const fps=Number(opt.film),duration=await page.evaluate(()=>window.study.duration);
      if(views.some((v,i)=>i&&v.time<=views[i-1].time))throw Error('The shots of a film need rising times');
      const start=views[0].time,end=views.length>1?views.at(-1).time:duration;
      const count=Math.round((end-start)*fps);
      if(count<2)throw Error('Nothing to film between '+start+' and '+end+' s');
      film={fps,shutter:opt.photo?Number(opt.shutter??180):null,start,end,count,keys:views};
      matched?.checkFilm(film,duration);
      frames=Array.from({length:count},(_,i)=>({keys:views,time:start+i/fps,open:(film.shutter??0)/360/fps}));
    }
    const expose=i=>page.evaluate(p=>window.study.shot(p),
      matched?{...frames[i],headFrame:matched.frames[i]}:frames[i]);
    for (const [i,shot] of frames.entries()){
      let result;
      try{
        result=await expose(i);
      }catch(error){
        // Summed film frames have absolute timestamps and deterministic seeds.
        // Live rendering can depend on the previous frame, so never restart it.
        if(!film || !opt.photo || !i || (film.recoveries?.length??0)>=3 ||
           !/\b(?:GPU_CANVAS|ANIMATION_OUTPUT)_DEVICE_LOST\b/.test(error.message))throw error;
        const previous=shots[i-1];
        const loss={frame:i,time:shot.time,reason:error.message,repeat:previous.file,sha256:previous.sha256};
        await writeFile(path.join(output,'device-loss-'+i+'.json'),JSON.stringify(loss,null,2)+'\n',{flag:'wx'});
        console.error('GPU lost at frame '+i+'. Checking the preceding frame on a new device.',error.message);
        await browser.close();
        page=await startCamera();
        if(browser.version()!==version)throw Error('Browser changed during the film');
        const repeat=await expose(i-1);
        matched?.check(i-1,repeat);
        if(repeat.adapter!==previous.result.adapter || repeat.executed.missing.length ||
           sha(await page.screenshot())!==previous.sha256)
          throw Error('Could not reproduce '+previous.file+' after device loss');
        (film.recoveries??=[]).push(loss);
        result=await expose(i);
      }
      matched?.check(i,result);
      const file=film?String(shots.length).padStart(5,'0')+'.png':String(shots.length).padStart(3,'0')+'-'+shot.view+'.png';
      const bytes=await page.screenshot({path:path.join(output,file)});
      let linear;
      if(opt.linear){
        // Retain precisely the accumulation behind this PNG, including lens
        // jitter, surface scattering and all requested incident light.
        const encoded=await page.evaluate(async()=>{
          const rgba=await window.study.read();
          if(!(rgba instanceof Float32Array) || new Uint8Array(new Uint32Array([1]).buffer)[0]!==1)
            throw Error('Expected little-endian float32 exposure');
          const data=new Uint8Array(rgba.buffer,rgba.byteOffset,rgba.byteLength);
          let binary='';
          for(let i=0;i<data.length;i+=16384)binary+=String.fromCharCode(...data.subarray(i,i+16384));
          return btoa(binary);
        });
        const raw=Buffer.from(encoded,'base64');
        if(raw.length!==16*viewport.width*viewport.height)throw Error('Incorrect exposure dimensions');
        linear={file:file.slice(0,-4)+'.rgba32f',format:'rgba32float-le',sha256:sha(raw)};
        await writeFile(path.join(output,linear.file),raw,{flag:'wx'});
      }
      // Keep the original request intact for a possible repeat.
      const saved={...shot};
      if(film)delete saved.keys;
      // Read after the PNG, before the camera or pose can change for the next frame.
      const exposureMeter=meter?meter.meterReading(result,await page.evaluate(()=>window.readStudioMeter())):undefined;
      shots.push({file,sha256:sha(bytes),shot:saved,result,linear,exposureMeter});
      if(!film||shots.length%24===1)console.log(file,bytes.length,result.height,result.adapter,result.requested?.name);
      if(result.executed.missing.length)console.error(file+': did not run: '+result.executed.missing.join(', '));
    }
    if(film)Object.assign(film,encode(film,output));
    const record={version,viewport,hashes:Object.fromEntries(hashes),warnings,film,shots,
      matchedHead:matched?.reference};
    await writeFile(path.join(output,'capture.json'),JSON.stringify(record,null,2)+'\n',{flag:'wx'});
    if(!opt['allow-missing'] && shots.some(s=>s.result.executed.missing.length))process.exitCode=1;
  } finally {
    await browser?.close();
    server.close();
  }
}
