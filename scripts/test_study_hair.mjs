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
            sides[name] = {points, mm:(visible || sample).span_mm, visible:!!visible,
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
                        if (line.visible) peak = Math.max(peak, line.mm);
                        ok(el('switch').hidden === !line.other, 'wrong sampled line option');
                        if (line.other) {
                            el('sample').click();
                            check(line.other);
                            link = '#' + fit.key + '/' + n + '/' + side + '/sample';
                            ok(el('shot').hash === link, 'wrong link');
                            el('sample').click();
                            alternatives++;
                        }
                        el('mark').click();
                        ok(getComputedStyle(svg).display === 'none', 'marker still shown');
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
            return {views, lines, alternatives, jumps, link};
        }, cases);
        assert.equal(result.views, 232);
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
