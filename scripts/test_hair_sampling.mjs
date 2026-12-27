/** Exercise every paired original and every chart value in the saved sampling review, offline. */
import assert from 'node:assert/strict';
import {createHash} from 'node:crypto';
import {mkdir, readFile, writeFile} from 'node:fs/promises';
import {createRequire} from 'node:module';
import path from 'node:path';
import {pathToFileURL} from 'node:url';

const {chromium} = createRequire(new URL('../out/vis/package.json', import.meta.url))('playwright-core');
const [folder, output] = process.argv.slice(2);
assert(folder && output, 'Expected STUDY_FOLDER and NEW_DIR');
const file = name => path.join(folder, name);
const url = pathToFileURL(file('index.html')).href;
const sha = bytes => createHash('sha256').update(bytes).digest('hex');
async function checked(name, digest) {
    const raw = await readFile(file(name));
    assert.equal(sha(raw), digest, name);
    return raw;
}
const saved = await readFile(file('report.json')), report = JSON.parse(saved);
assert.equal(report.schema, 'frankenpeople.hair-sampling/1');
assert.equal(report.exit_status, 0);
assert.equal(report.photographic_acceptance, false);
assert.equal(report.frames_per_take, 96);
assert.equal(report.fps, 24);
await checked('index.html', report.review_sha256);
const heads = Object.keys(report.cases);
assert.equal(heads.length, 4);
const studies = {};
for (const key of heads) {
    const study = report.cases[key];
    const frames = JSON.parse(await checked(key+'/measurements.json', study.measurements));
    assert.equal(frames.length, 96);
    for (const mode of ['output','live','reference','without']) {
        const location = key+'/'+mode+'/', take = study.takes[mode];
        const capture = JSON.parse(await checked(location+'capture.json', take.capture));
        await checked(location+'film.mp4', take.video);
        assert.equal(capture.shots.length, 96);
        for (const [n,shot] of capture.shots.entries()) {
            assert.equal(shot.file, String(n).padStart(5, '0')+'.png');
            await checked(location+shot.file, shot.sha256);
        }
    }
    studies[key] = {summary:study.summary, frames:frames.map(row => ({part:row.part, scores:row.scores}))};
}

async function exercise(studies) {
    const $ = id => document.getElementById(id);
    const need = (v, text) => { if (!v) throw Error(text+' at '+location.hash); };
    const tick = () => new Promise(requestAnimationFrame);
    const fixed = n => n == null ? '—' : n.toFixed(2);
    const names = ['Output', 'Live'], modes = ['output', 'live'];
    const seen = new Set();
    let pairs = 0, checked = 0;
    const set = (id, value) => {
        $(id).value = value;
        $(id).dispatchEvent(new Event(id==='frame'?'input':'change'));
    };
    async function wait(hash) {
        const start = performance.now();
        while (hash !== location.hash) {
            need($('alert').hidden, $('alert').textContent);
            need(performance.now()-start < 15000, 'Timed out waiting for '+hash);
            await tick();
        }
        need(document.documentElement.scrollWidth<=innerWidth, 'Horizontal overflow');
        need($('alert').hidden, $('alert').textContent);
    }
    for (const [key,study] of Object.entries(studies)) {
        document.querySelector('[data-head="'+key+'"]').click();
        for (const [pair,left,right] of [['density','output','live'],['mask','reference','without']]) {
            set('pair', pair);
            for (const [n,row] of study.frames.entries()) {
                const number = n+1;
                set('frame',number);
                await wait('#'+[key,number,pair,'scalp','change',0].join('/'));
                const cards = document.querySelectorAll('figure');
                for (const [i,mode] of [left,right].entries()) {
                    const image = cards[i].querySelector('img'), links = cards[i].querySelectorAll('a');
                    const prefix = key+'/'+mode+'/', expected = prefix+String(n).padStart(5,'0')+'.png';
                    need(image.getAttribute('src')===expected && image.complete, 'Wrong image');
                    need(image.naturalWidth===(pair==='mask'?1920:640), 'Wrong frame dimensions');
                    need(links[0].href===image.src && links[1].getAttribute('href')===prefix+'film.mp4', 'Wrong file link');
                    seen.add(expected);
                }
                need(document.querySelector('.strip [aria-pressed=true]').dataset.part===row.part,'Wrong section');
                const legend = document.querySelectorAll('.legend strong');
                for (const [i,mode] of modes.entries()) {
                    const change = row.scores[mode].scalp.change?.mae;
                    need(legend[i].textContent===names[i]+'  '+fixed(change), 'Wrong change');
                    const stats = study.summary[row.part][mode];
                    const values = ['change','error','excess'].map(k=>fixed(stats.scalp[k].mae));
                    values.push(fixed(stats.median_gpu_ms));
                    const cells = Array.from(document.querySelectorAll('tbody td:nth-child('+(i+2)+')'), c=>c.textContent);
                    need(JSON.stringify(values)===JSON.stringify(cells), 'Wrong section means');
                    checked += 1+values.length;
                }
                pairs++;
            }
        }
        set('pair','reference');
        for (const area of ['core','edge','outside','scalp']) for (const metric of ['error','excess','change']) {
            set('area',area);set('metric',metric);set('frame',68);
            await wait('#'+[key,68,'reference',area,metric,0].join('/'));
            const legend = document.querySelectorAll('.legend strong');
            for (const [i,mode] of modes.entries()) {
                const value = study.frames[67].scores[mode][area][metric].mae;
                need(legend[i].textContent===names[i]+'  '+fixed(value), 'Wrong area or metric');
                checked++;
            }
        }
    }
    // Race two slow loads against the last request. A late decode must never replace the chosen frame.
    set('pair','mask');set('frame',34);set('frame',51);set('pair','density');set('frame',91);
    $('follow').click();
    await wait('#'+[Object.keys(studies).at(-1),91,'density','scalp','change',1].join('/'));
    const images = document.querySelectorAll('.picture img');
    need(images[0].src.endsWith('/00090.png') && images[1].src.endsWith('/00090.png'),'Stale frame');
    need(images[0].style.transform && images[0].style.transform===images[1].style.transform,'Unpaired crops');
    return {images:seen.size,pairs,checked};
}

await mkdir(output);
const browser = await chromium.launch({
    executablePath:process.env.CHROMIUM_PATH ?? '/Applications/Google Chrome.app/Contents/MacOS/Google Chrome',
    headless:true, args:['--no-first-run','--mute-audio'],
});
const checks = [];
try {
    for (const [width,height] of [[1360,990],[390,844]]) {
        const phone = width < 600;
        const context = await browser.newContext({offline:true,viewport:{width,height},isMobile:phone,hasTouch:phone});
        const page = await context.newPage(), errors = [];
        page.on('pageerror', err => errors.push(String(err)));
        page.on('console', e => { if (e.type()==='error') errors.push(e.text()); });
        page.on('request', r => { if (!r.url().startsWith(new URL('.',url).href)) errors.push(r.url()); });
        await page.goto(url);
        await page.waitForFunction(()=>document.querySelectorAll('.picture img').length===2);
        const result = await page.evaluate(exercise, studies);
        assert.equal(result.images, 1536);
        assert.equal(result.pairs, 768);
        assert.equal(result.checked, 7776);
        await page.locator('#play').click();
        await page.waitForFunction(()=>document.querySelector('#play').getAttribute('aria-pressed')==='false' &&
            document.querySelector('#frame').value==='96');
        await page.locator('[data-part=near]').click();
        await page.waitForFunction(()=>location.hash.includes('/67/'));
        await page.locator('#prev').click();
        await page.waitForFunction(()=>location.hash.includes('/66/'));
        const bookmark = page.url();
        await page.reload();
        await page.waitForFunction(()=>document.querySelectorAll('.picture img').length===2);
        assert.equal(page.url(), bookmark);
        assert.equal(await page.locator('#frame').inputValue(),'66');
        assert.equal(await page.locator('#follow').getAttribute('aria-pressed'),'true');
        await page.screenshot({path:path.join(output,width+'.png'),fullPage:true});
        assert.deepEqual(errors, []);
        checks.push({width,height,...result,link:new URL(bookmark).hash});
        console.log(JSON.stringify(checks.at(-1)));
        await context.close();
    }
} finally {
    await browser.close();
}
const receipt = {index:report.review_sha256, report:sha(saved), checks};
await writeFile(path.join(output,'review.json'),JSON.stringify(receipt,null,2)+'\n',{flag:'wx'});
