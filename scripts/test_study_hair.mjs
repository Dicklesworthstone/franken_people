/** Check the saved hair review in Chrome with the studio's existing Playwright installation. */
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
const saved = await readFile(file('report.json'));
const report = JSON.parse(saved);
assert.equal(report.exit_status, 0);
assert.equal(report.photographic_acceptance, false);
assert.equal(report.cases.length, 8);
const sha = bytes => createHash('sha256').update(bytes).digest('hex');
const index = sha(await readFile(file('index.html')));
assert.equal(index, report.review_sha256);
const cases = [];
for (const {key, stills, film} of report.cases) {
    assert.equal(stills.frames.length, 5);
    assert.equal(film.frames.length, 24);
    const movie = key + '/turn/film.mp4';
    assert.equal(sha(await readFile(file(movie))), film.video_sha256);
    const views = [];
    for (const row of [...stills.frames, ...film.frames]) {
        const src = key + (views.length < 5 ? '/stills/' : '/turn/') + row.file;
        assert.equal(sha(await readFile(file(src))), row.sha256);
        const sides = {};
        for (const name of row.outline.inspect_over_10_mm) {
            const {longest:sample, visible_multiple:visible} = row.outline.sides[name];
            const endpoints = line => [line.start_px, line.end_px];
            const points = endpoints(visible || sample);
            const raw = endpoints(sample);
            sides[name] = {points, mm:(visible || sample).span_mm, visible:!!visible, profile:visible?.between_samples.profile,
                other: JSON.stringify(points) !== JSON.stringify(raw) ? raw : null};
        }
        views.push({src, sides, digest:row.sha256});
    }
    cases.push({key, movie, views});
}
await mkdir(output);
const browser = await chromium.launch({
    executablePath:process.env.CHROMIUM_PATH ?? '/Applications/Google Chrome.app/Contents/MacOS/Google Chrome',
    headless:true, args:['--no-first-run', '--mute-audio'],
});
const checks = [];
try {
    for (const [width,height] of [[1360,990], [390,844]]) {
        const phone = width < 600;
        const context = await browser.newContext({offline:true, viewport:{width,height}, isMobile:phone, hasTouch:phone});
        const page = await context.newPage();
        const errors = [];
        page.on('pageerror', e => errors.push(String(e)));
        page.on('console', e => { if (e.type() === 'error') errors.push(e.text()); });
        page.on('request', r => { if (!r.url().startsWith(new URL('.', url).href)) errors.push(r.url()); });
        await page.goto(url);
        await page.waitForSelector('body[data-view]');
        const result = await page.evaluate(async cases => {
            const el = id => document.getElementById(id);
            const svg = document.querySelector('svg');
            const ok = (pass, label) => {
                if (!pass) throw Error(document.body.dataset.view + ' · ' + label);
            };
            let views = 0, lines = 0, alternatives = 0, jumps = 0;
            let link;
            let profiles = 0, edges = 0, between = 0, edgeLink;
            async function inspect(line, side, href) {
                const hidden = () => el('trace').hidden && el('target').hasAttribute('hidden');
                if (!line.visible) {
                    ok(hidden(), 'profile on sampled line');
                    return;
                }
                profiles++;
                const {pieces, extra_strips:extra} = line.profile;
                const axis = ['top','bottom'].includes(side) ? 0 : 1;
                const [a,b] = line.points;
                const step = pieces.map((p,i) => i ? Math.abs(p.depth_m[0]-pieces[i-1].depth_m[1]) : 0);
                const largest = step.indexOf(Math.max(...step));
                const inv = pieces.flatMap(p => p.depth_m.map(z => 1/z));
                const lo = Math.min(...inv), hi = Math.max(...inv);
                const screenY = z => hi === lo ? 50 : 94 - 88*(1/z-lo)/(hi-lo);
                const screenX = n => 1000*(n-a[axis])/(b[axis]-a[axis]);
                ok(!el('trace').hidden && !el('target').hasAttribute('hidden'), 'missing profile');
                ok(el('between').hidden === !extra.length, 'wrong between-sample option');
                await el('crop').decode();
                ok(el('crop').currentSrc === el('image').currentSrc, 'wrong inset source');
                const selected = i => ok(el('shot').hash === href+'/edge/'+(i+1), 'wrong edge link');
                selected(largest);
                if (extra.length) {
                    el('between').click();
                    let i = pieces.findIndex((p,j) => j > largest && extra.includes(p.strip));
                    if (i < 0) i = pieces.findIndex(p => extra.includes(p.strip));
                    selected(i);
                    between++;
                    el('step').click();
                    selected(largest);
                }
                for (let i=largest; i>0; i--) el('back').click();
                for (const [i,p] of pieces.entries()) {
                    if (i) el('forth').click();
                    selected(i);
                    const text = el('entry').textContent;
                    const [u,v] = p.depth_m;
                    const z = 2000*u*v/(u+v);
                    ok(text.startsWith('Strip '+p.strip+'\nDepth '+z.toFixed(2)+' mm'), 'wrong strip or depth');
                    if (i) ok(text.includes('Step '+(step[i]*1000).toFixed(2)+' mm'), 'wrong step');
                    ok(text.includes('Only between samples') === extra.includes(p.strip), 'wrong sampling');
                    const center = (p.from_px+p.to_px)/2, t = (center-a[axis])/(b[axis]-a[axis]);
                    const offset = (p.offset_px[0]+p.offset_px[1])/2;
                    const cross = a[1-axis]*(1-t)+b[1-axis]*t+offset;
                    const [x,y] = axis ? [cross,center] : [center,cross];
                    const chart = el('chosen');
                    for (const [s,w,h] of [[0,p.from_px,u], [chart.getTotalLength(),p.to_px,v]]) {
                        const q = chart.getPointAtLength(s);
                        ok(Math.hypot(q.x-screenX(w),q.y-screenY(h))<.001, 'wrong depth graph');
                    }
                    const marker = el('target'), crop = el('crop').getBoundingClientRect();
                    const box = el('inset').getBoundingClientRect();
                    ok(Math.hypot(marker.cx.baseVal.value-x,marker.cy.baseVal.value-y)<.001, 'wrong projected edge');
                    // A translated bounding rectangle can round the two ends differently. Check the
                    // pixel dimensions in layout space and the centre in viewport coordinates.
                    const photo = el('crop'), transform = new DOMMatrixReadOnly(getComputedStyle(photo).transform);
                    ok(photo.offsetWidth === 4*640 && photo.offsetHeight === 4*608 && transform.is2D &&
                       transform.a === 1 && transform.d === 1 && !transform.b && !transform.c, 'wrong magnification');
                    ok(Math.hypot(crop.left+4*x-box.left-box.width/2,crop.top+4*y-box.top-box.height/2)<.05,
                       'wrong inset centre');
                    ok(el('back').disabled === (i===0) && el('forth').disabled === (i===pieces.length-1), 'step bounds');
                    edges++;
                }
                edgeLink = el('shot').hash;
            }
            for (const [i,fit] of cases.entries()) {
                el('fits').children[i].click();
                ok(el('movie').getAttribute('href') === fit.movie, 'wrong film');
                let peak = 0;
                for (const [n,frame] of fit.views.entries()) {
                    el('views').children[Math.min(n,5)].click();
                    if (n >= 5) {
                        el('scrub').value = n-5;
                        el('scrub').dispatchEvent(new Event('input'));
                    }
                    await el('image').decode();
                    ok(el('image').getAttribute('src') === frame.src && el('source').getAttribute('href') === frame.src,
                       'wrong photograph');
                    ok(el('evidence').textContent.includes(frame.digest), 'different digest');
                    const expected = new Set(Object.keys(frame.sides));
                    ok(el('sides').childElementCount === expected.size, 'wrong warning count');
                    ok(document.documentElement.scrollWidth <= innerWidth, 'horizontal scroll');
                    const box = el('image').getBoundingClientRect();
                    function check(points) {
                        ok(getComputedStyle(svg).display !== 'none', 'missing marker');
                        for (const [j,[x,y]] of points.entries()) {
                            const r = svg.children[j+1].getBoundingClientRect();
                            const dx = r.left + r.width/2 - box.left - x*box.width/640;
                            const dy = r.top + r.height/2 - box.top - y*box.height/608;
                            ok(Math.hypot(dx,dy) < .05, 'misplaced endpoint');
                        }
                    }
                    for (let b=0; b<el('sides').childElementCount; b++) {
                        el('sides').children[b].click();
                        const button = el('sides').children[b];
                        const side = button.firstChild.textContent.trim().toLowerCase();
                        ok(expected.delete(side), 'wrong side');
                        const line = frame.sides[side];
                        ok(button.lastChild.textContent === line.mm.toFixed(2) + ' mm', 'wrong length');
                        check(line.points);
                        await inspect(line, side, '#'+fit.key+'/'+n+'/'+side);
                        if (line.visible) peak = Math.max(peak, line.mm);
                        ok(el('switch').hidden === !line.other, 'wrong sampled line option');
                        if (line.other) {
                            el('sample').click();
                            check(line.other);
                            ok(el('trace').hidden && el('target').hasAttribute('hidden'), 'profile on alternate');
                            link = '#' + fit.key + '/' + n + '/' + side + '/sample';
                            ok(el('shot').hash === link, 'wrong link');
                            el('sample').click();
                            alternatives++;
                        }
                        el('mark').click();
                        ok(getComputedStyle(svg).display === 'none' && el('trace').hidden, 'marker still shown');
                        lines++;
                    }
                    views++;
                }
                ok(el('peak').hidden === !peak, 'wrong jump option');
                if (peak) {
                    el('peak').click();
                    const [subject,id,side] = el('shot').hash.split('/');
                    ok(subject === '#' + fit.key, 'wrong jump subject');
                    const line = fit.views[Number(id)].sides[side];
                    ok(line.visible && line.mm === peak, 'jump missed the longest span');
                    await el('image').decode();
                    ok(el('image').getAttribute('src') === fit.views[Number(id)].src, 'wrong jump frame');
                    jumps++;
                }
            }
            return {views, lines, alternatives, jumps, link, profiles, edges, between, edgeLink};
        }, cases);
        assert.equal(result.views, 232);
        if (result.edgeLink) {
            await page.goto(url + result.edgeLink);
            await page.reload();
            assert.equal(await page.locator('#shot').evaluate(e => e.hash), result.edgeLink);
            assert(await page.locator('#trace').isVisible());
        }
        if (result.link) {
            await page.goto(url + result.link);
            await page.reload();
            assert.equal(await page.locator('#shot').evaluate(e => e.hash), result.link);
            assert(await page.locator('#sample').isChecked());
        }
        await page.locator('#image').evaluate(img => img.decode());
        await page.screenshot({path:path.join(output,width+'.png'),fullPage:true});
        assert.deepEqual(errors, []);
        checks.push({width,height,...result});
        await context.close();
    }
} finally {
    await browser.close();
}
await writeFile(path.join(output,'review.json'), JSON.stringify({index, report:sha(saved), checks}, null, 2)+'\n', {flag:'wx'});
console.log(JSON.stringify(checks));
