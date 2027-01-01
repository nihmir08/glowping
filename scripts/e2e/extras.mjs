// A look from outside, load test, map and themes, with made-up numbers.
import { mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { open, sleep, work } from '../harness.mjs';
import { finish, menuOf, ok, table, trouble } from './common.mjs';

let app = await open();
const menu = menuOf(app);
await app.until(`document.querySelector('h1')`);

let done;
await app.pretend({ start: { id: 0, host: 'example.org', ip: '203.0.113.6', v6: false, both: true, began: Date.now() }, close: null, stop: null, outside: new Promise((resolve) => (done = resolve)) });
await app.type('example.org');
await app.key('Enter', 13, 0, '\r');
await app.until(`document.querySelector('input')?.value === 'example.org' && document.querySelector('.act')`, 1000);
await app.feed({ ...table, statement: trouble, other: null, reference: null, next: 'outside' });
ok('offers a look from outside', (await app.until(`document.querySelector('.info .button')?.textContent === 'Von außen prüfen'`, 1000)) !== null);
await app.click('.info .button');
ok('first says who learns what', (await app.until(`document.querySelector('dialog')?.textContent.includes('globalping.io')`, 1000)) !== null);
await app.shot('outside-before');
await app.click('dialog .primary');
await app.until(`document.querySelector('dialog .busy')`, 1000);
await sleep(200);
const look = (country, city, network, loss, average) => ({ country, city, network, loss, average });
const looks = [look('DE', 'Hamburg', 'Deutsche Telekom', 0, 21.4), look('DE', 'Frankfurt', 'netcup', 0, 4.1), look('NL', 'Amsterdam', 'LeaseWeb', 6.25, 9.8), look('GB', 'London', 'OVH', 0, 14.2), look('US', 'Buffalo', 'HostPapa', null, null), look('JP', 'Tokyo', 'xTom', null, null)];
await app.feed(looks);
await sleep(200);
await app.shot('outside-busy');
await app.feed(looks.map((one, i) => (i === 4 ? { ...one, loss: 0, average: 96 } : one)));
done({ level: 'good', title: 'Von außen ist das Ziel in Ordnung', text: '5 von 5 Orten erreichen es ohne Verlust. Das Problem liegt also auf deiner Seite oder auf dem Weg von dir dorthin.' });
ok('shows what others see', (await app.until(`document.querySelector('dialog .info b')?.textContent === 'Von außen ist das Ziel in Ordnung'`, 2000)) !== null && (await app.js(`[...document.querySelectorAll('dialog li b')].map((e) => e.textContent).slice(0, 2).join(' | ')`)) === 'Du | Hamburg, Deutschland', await app.js(`document.querySelector('dialog ul').innerText.replaceAll(/\\s+/g, ' ')`));
await app.shot('outside');
await app.key('Escape', 27);

// ---------------------------------------------------------------- Load test and map, with made-up numbers
await app.pretend({ close: null, stop: null, stop_load: null, load: new Promise((resolve) => (done = resolve)) });
await menu('Mehr', 'Lasttest');
ok('first says how much it transfers', (await app.until(`document.querySelector('dialog')?.textContent.includes('1 GB')`, 1000)) !== null);
await app.click('dialog .primary');
await app.until(`document.querySelector('.parts')`, 1000);
const beat = (from, to, ms) => Array.from({ length: (to - from) * 10 }, (_, n) => [from + n / 10, ms + ((n * 7) % 11)]);
await app.feed({ part: 'idle', pings: beat(0, 4, 14), speed: null });
await app.feed({ part: 'down', pings: [...beat(6, 13, 62), [13.2, -1]], speed: 912 });
ok('shows the numbers while it runs', (await app.until(`document.querySelector('.parts').innerText.replaceAll(/\\s+/g, ' ').includes('Herunterladen 67,0 ms 912 Mbit/s')`, 1000)) !== null, await app.js(`document.querySelector('.parts').innerText.replaceAll(/\\s+/g, ' ')`));
await app.feed({ part: 'up', pings: beat(15, 23, 120), speed: 48.3 });
done({ idle: { ping: 14.2, loss: 0, speed: null }, down: { ping: 66.8, loss: 1, speed: 903.4 }, up: { ping: 124.9, loss: 0, speed: 47.6 }, statement: { level: 'bad', title: 'Unter Last bricht der Ping ein', text: 'Beim Hochladen steigt er um 111 ms. Anrufe und Spiele stocken dann.' } });
ok('and the result', (await app.until(`document.querySelector('dialog .info b')?.textContent === 'Unter Last bricht der Ping ein'`, 1000)) !== null);
await app.shot('load');
await app.key('Escape', 27);

await app.until(`!document.querySelector('dialog')`, 1000);
const site = (city, country, latitude, longitude, source = 'name') => ({ city, country, latitude, longitude, source });
const places = [null, site('Nuremberg', 'DE', 49.45, 11.08), site('Frankfurt', 'DE', 50.11, 8.68), site('Frankfurt', 'DE', 50.11, 8.68, 'neighbor'), site('London', 'GB', 51.51, -0.13, 'database'), site('Ashburn', 'US', 39.04, -77.49)];
await app.pretend({ close: null, stop: null, prefer: null, atlas: { created: null, size: 0 }, locate: places });
await app.key('4', 52, 2);
const stops = `[...document.querySelectorAll('.stop')].map((e) => e.getAttribute('aria-label')).join(' | ')`;
ok('the map shows the places in order', (await app.until(`${stops} === '1: Nuremberg | 2: Frankfurt | 3: London | 4: Ashburn'`, 3000)) !== null, await app.js(stops));
ok('and where the trouble begins', (await app.js(`[...document.querySelectorAll('.stop')].map((e) => Number(e.classList.contains('broken'))).join('')`)) === '0111');
const steps = `[...document.querySelectorAll('aside .step')].map((e) => e.innerText.replaceAll(/\\s+/g, ' ').trim()).join(' | ')`;
ok('the way is described next to it', /Nuremberg.*Station 2 \| .*Frankfurt.*Stationen 3–4 \| .*London.*Station 5 ?Ort unsicher \| .*Ashburn/.test(await app.js(steps)), await app.js(steps));
ok('more places are only fetched when asked', await app.js(`document.querySelector('aside .notes').textContent.includes('60 MB')`));
await sleep(300);
await app.shot('map-world');
await app.click('.stop[aria-label="2: Frankfurt"]');
ok('a click lists the stations there', (await app.until(`document.querySelectorAll('aside .step .stations li').length === 2`, 1000)) !== null, await app.js(`document.querySelector('aside .step .stations')?.innerText.replaceAll(/\\s+/g, ' ')`));
await sleep(300);
await app.shot('map-open');
await app.click('.stop[aria-label="2: Frankfurt"]');
await app.send('Emulation.setDeviceMetricsOverride', { width: 640, height: 480, deviceScaleFactor: 1, mobile: false });
await sleep(500);
ok('the map fits into the smallest window', await app.js(`document.body.scrollWidth <= innerWidth && document.querySelector('.map').clientHeight > 120 && document.querySelector('aside').getBoundingClientRect().height > 60`), await app.js(`JSON.stringify(['.map', 'aside'].map((e) => { const r = document.querySelector(e).getBoundingClientRect(); return [r.x, r.y, r.width, r.height].map(Math.round) }))`));
await app.shot('map-narrow');
await app.send('Emulation.clearDeviceMetricsOverride');
await sleep(300);
// Roughly the same: reading the picture makes the browser draw edges a little differently.
const painted = `(() => { const c = document.querySelector('.map canvas'); const all = c.getContext('2d').getImageData(0, 0, c.width, c.height).data; let sum = 0; for (let i = 0; i < all.length; i += 4) sum += all[i] + all[i + 3]; return sum })()`;
const once = await app.js(painted);
await app.click('.zoom .button');
await app.until(`document.querySelectorAll('.zoom .button').length === 3`, 500);
await app.click('.zoom .button:last-child');
ok('zooming can be undone', (await app.until(`document.querySelectorAll('.zoom .button').length === 2`, 1500)) !== null);
ok('nothing of the earlier pictures shines through', (await app.until(`Math.abs(${painted} / ${once} - 1) < 0.01`, 1500)) !== null, `${once} / ${await app.js(painted)}`);

// A large website: everything is close, and the map says why.
await app.pretend({ close: null, stop: null, prefer: null, atlas: { created: null, size: 0 }, locate: [null, ...Array(5).fill(site('Frankfurt', 'DE', 50.11, 8.68, 'neighbor'))], start: { id: 2, host: 'www.example.com', ip: '203.0.113.6', v6: false, both: false, began: Date.now() } });
await app.key('t', 84, 2);
await app.until(`document.querySelector('h1')`, 1000);
await app.type('www.example.com');
await app.key('Enter', 13, 0, '\r');
await app.until(`document.querySelector('.act')`, 1000);
await sleep(200);
const near = { ...table, rows: table.rows.map((row) => ({ ...row, loss: 0, best: 0.5 + row.nr / 5, average: 0.7 + row.nr / 5, samples: row.samples.map(Math.abs) })), stations: table.stations.map((station, i) => ({ ...station, mark: null, ...(i === 5 && { asn: 54113, network: 'Fastly' }) })) };
await app.feed({ ...near, statement: { level: 'good', title: 'Alles in Ordnung', text: '' }, other: null, reference: null, next: null });
const arrival = `document.querySelector('aside .end:last-child')?.innerText.replaceAll(/\\s+/g, ' ')`;
ok('the map explains why a large website is next door', (await app.until(`${arrival}?.includes('Antwortet aus Frankfurt') && ${arrival}.includes('läuft bei Fastly')`, 2000)) !== null, await app.js(arrival));
await sleep(300);
await app.shot('map-near');
await app.key('w', 87, 2);
await sleep(200);

// ---------------------------------------------------------------- Themes
await app.key(',', 188, 2);
await app.until(`document.querySelectorAll('select').length === 3`, 1000);
const choose = (label, value) => app.js(`(() => { const s = document.querySelector('select[aria-label="${label}"]'); s.value = '${value}'; s.dispatchEvent(new Event('change', { bubbles: true })) })()`);
await app.until(`document.querySelector('option[value=retro]')`, 1500);
const color = (name) => `getComputedStyle(document.documentElement).getPropertyValue('${name}').trim()`;
const windows = await app.js(color('--accent'));
for (const [id, accent] of [['neon-glass', '#8b7cff'], ['retro', '#000080'], ['midnight', null]]) {
  await choose('Theme', id);
  ok(`theme ${id}`, (await app.until(accent ? `${color('--accent')} === '${accent}'` : `${color('--card')} === '#0c0c0c'`, 1500)) !== null, await app.js(color('--accent')));
  await app.until(`matchMedia('(prefers-color-scheme: ${id === 'retro' ? 'light' : 'dark'})').matches`, 1500);
  await app.shot(`theme-${id}-settings`);
  await app.click('.back');
  for (const [digit, view] of [['1', 'table'], ['2', 'route'], ['4', 'map']]) {
    await app.key(digit, digit.charCodeAt(0), 2);
    await sleep(350);
    await app.shot(`theme-${id}-${view}`);
  }
  await app.key(',', 188, 2);
  await app.until(`document.querySelectorAll('select').length === 3`, 1000);
}
ok('a theme can bring its own mode', await app.js(`document.querySelector('select[aria-label=Farbmodus]').disabled && matchMedia('(prefers-color-scheme: dark)').matches`));
mkdirSync(join(work, 'data', 'themes'), { recursive: true });
const mine = join(work, 'data', 'themes', 'mine.css');
writeFileSync(mine, '/* name: Mein Theme */ :root { --accent: #123456 } .button { background: rgb(1, 2, 3) }');
await app.js(`dispatchEvent(new Event('focus'))`);
ok('own files appear in the list', (await app.until(`[...document.querySelectorAll('optgroup option')].some((e) => e.textContent === 'Mein Theme')`, 1500)) !== null);
await choose('Theme', 'mine.css');
ok('simple rules of a theme win', (await app.until(`${color('--accent')} === '#123456' && getComputedStyle(document.querySelector('.page .button')).backgroundColor === 'rgb(1, 2, 3)'`, 1500)) !== null);
await sleep(1500);
writeFileSync(mine, '/* name: Mein Theme */ :root { --accent: #654321 } #app { display: none !important }');
ok('saved changes appear at once', (await app.until(`${color('--accent')} === '#654321'`, 3000)) !== null);
await app.js(`window.__TAURI_INTERNALS__.invoke('wear', { theme: 'mine.css', mode: 'light' })`);
ok('light and dark can be chosen', (await app.until(`matchMedia('(prefers-color-scheme: light)').matches`, 1500)) !== null);
await app.pretend(null);
ok('closes with a broken theme', (await app.close()) === 0);
app = await open('de', '--no-theme');
ok('--no-theme helps out of it', (await app.until(`document.querySelector('#app')?.offsetHeight > 0 && document.querySelector('h1') && ${color('--accent')} === '${windows}'`, 3000)) !== null || (await app.js(`document.querySelector('#app').offsetHeight > 0`)), await app.js(color('--accent')));
await app.key(',', 188, 2);
await app.until(`document.querySelectorAll('select').length === 3`, 1000);
await app.until(`document.querySelector('option[value=retro]')`, 1500);
await choose('Theme', '');
await app.js(`window.__TAURI_INTERNALS__.invoke('wear', { theme: '', mode: null })`);
ok('and back to Windows', JSON.parse(readFileSync(join(work, 'data', 'settings.json'), 'utf8')).theme === '');
await app.key('1', 49, 2);
await app.click('.back');
await app.js(`window.__TAURI_INTERNALS__.invoke('prefer', { view: 'table' })`);
ok('closes again', (await app.close()) === 0);

finish();
