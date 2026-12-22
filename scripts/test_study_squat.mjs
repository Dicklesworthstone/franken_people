/** Exercise the offline squat page in Chrome. Uses the studio's existing Playwright installation. */
import assert from 'node:assert/strict';
import {mkdir, writeFile} from 'node:fs/promises';
import {createRequire} from 'node:module';
import path from 'node:path';
import {pathToFileURL} from 'node:url';

const {chromium} = createRequire(new URL('../out/vis/package.json', import.meta.url))('playwright-core');
const [source, output] = process.argv.slice(2);
assert(source && output, 'Expected STUDY.html and NEW_DIR');
await mkdir(output);
const browser = await chromium.launch({
    executablePath:process.env.CHROMIUM_PATH ?? '/Applications/Google Chrome.app/Contents/MacOS/Google Chrome',
    headless:true, args:['--no-first-run','--mute-audio']
});
const results = [];
try {
    for (const phone of [false, true]) {
        const name = phone ? 'touch' : 'desktop';
        const viewport = phone ? {width:390,height:844} : {width:1330,height:925};
        const context = await browser.newContext({
            offline:true, viewport, isMobile:phone, hasTouch:phone,
            reducedMotion:phone ? 'reduce' : 'no-preference',
        });
        const page = await context.newPage();
        const errors = [];
        page.on('pageerror', error => errors.push(String(error)));
        page.on('console', line => {if (line.type() === 'error') errors.push(line.text())});
        page.on('request', request => {
            if (!/^(file|data):/.test(request.url())) errors.push('external request');
        });
        const press = async id => {
            const element = page.locator('#'+id);
            if (phone) await element.tap();
            else await element.click();
        };
        const picture = async label => page.screenshot({
            path:path.join(output,name+'-'+label+'.png'),fullPage:true
        });
        const frame = async (subject,i) => {
            await page.waitForFunction(label => document.body.dataset.frame === label, subject+'-'+i);
            const check = await page.evaluate(() => {
                const read = id => document.getElementById(id);
                const images = ['front','side'].map(id => read(id));
                return {
                    index:read('seek').valueAsNumber,
                    ready:images.every(im => im.complete && im.naturalWidth===550 && im.naturalHeight===624),
                    wide:document.documentElement.scrollWidth>window.innerWidth,
                    error:!read('error').hidden, phase:read('phase').textContent,
                    shift:parseFloat(read('travel').textContent),
                    time:parseFloat(read('time').textContent)
                };
            });
            assert.equal(check.index,i);
            assert(check.ready && !check.wide && !check.error,JSON.stringify(check));
            assert(check.phase.startsWith(i%2 ? 'Midpoint' : 'Key'));
            assert(Math.abs(check.time-i/48)<.00051);
            return check;
        };
        await page.goto(pathToFileURL(path.resolve(source)).href);
        await page.waitForSelector('body[data-frame]');
        const peak = Number(await page.locator('#seek').inputValue());
        const high = await frame('adult',peak);
        assert(peak%2 === 1 && high.shift > 0);
        assert.equal(await page.locator('#speed').innerText(),phone ? '0.25×':'0.5×');
        const controls = await page.locator('.controls').boundingBox();
        assert(controls.y+controls.height <= viewport.height, 'controls start below the fold');
        await picture('peak');
        await press('jump');
        const low = await frame('adult',60);
        assert(low.shift < high.shift);
        await press('child');
        await frame('child',60);
        await picture('bottom');
        await press('prev'); await frame('child',59);
        await press('next'); await frame('child',60);
        await press('speed');
        await press('play');
        await page.waitForFunction(() => document.querySelector('#seek').valueAsNumber>61);
        await press('play');
        assert.equal(await page.locator('#play').innerText(),'Play');
        await press('adult');
        await press('peak');
        await frame('adult',peak);
        // Change targets before Chrome can resolve its first decode. A delayed
        // pair must never repaint a different sample or a different subject.
        await page.evaluate(() => {
            for (const id of ['child','peak','adult','next','child','jump','prev']) {
                document.getElementById(id).click();
            }
        });
        await frame('child',59);
        const matched = await page.evaluate(() => {
            const sample = JSON.parse(document.getElementById('data').textContent).child.frames[59];
            return ['front','side'].every(id => document.getElementById(id).src ===
                'data:image/png;base64,'+sample[id]);
        });
        assert(matched,'images and measurements came from different frames');
        await press('adult');
        await frame('adult',59);
        let stepped = 0;
        if (!phone) {
            for (const subject of ['adult','child']) {
                await press(subject);
                await page.locator('#seek').press('Home');
                for (let i=0;i<=120;i++) {
                    if (i) await page.locator('#seek').press('ArrowRight');
                    await frame(subject,i);
                    stepped++;
                }
            }
            await press('play');
            await page.waitForFunction(() => document.querySelector('#seek').valueAsNumber < 60);
            await press('jump');
            await frame('child',60);
        } else {
            const rect = await page.locator('#seek').boundingBox();
            await page.touchscreen.tap(rect.x+rect.width/2,rect.y+rect.height/2);
            await frame('adult',60);
            for (const [width,height] of [[320,640],[844,390]]) {
                await page.setViewportSize({width,height});
                await frame('adult',60);
                await picture(String(width));
            }
            await page.setViewportSize(viewport);
        }
        await page.locator('summary').click();
        await picture('method');
        assert.equal(await page.locator('#comparison tr').count(),3);
        assert.deepEqual(errors,[]);
        const record = {name,viewport,peakIndex:peak,mm:high.shift,stepped,errors,version:browser.version()};
        console.log(JSON.stringify(record));
        results.push(record);
        await context.close();
    }
    await writeFile(path.join(output,'result.json'),JSON.stringify(results,null,2)+'\n',{flag:'wx'});
} finally {
    await browser.close();
}
