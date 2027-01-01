// Pictures for the README: the real program in English, fed with made-up results, on a desktop nobody sees.
// After `npm run app`: node scripts/readme-images.mjs
import { execFileSync } from 'node:child_process';
import { existsSync, mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import { join, resolve } from 'node:path';
import { pathToFileURL } from 'node:url';

process.env.GLOWPING_PART ??= '8';
const { open, shots, sleep } = await import('./harness.mjs');
const out = resolve('docs/images');
mkdirSync(out, { recursive: true });

const app = await open('en');
await app.until(`document.querySelector('h1')`);
const scheme = (value) => app.send('Emulation.setEmulatedMedia', { features: [{ name: 'prefers-color-scheme', value }] });
const size = (width, height) => app.send('Emulation.setDeviceMetricsOverride', { width, height, deviceScaleFactor: 1.5, mobile: false });
const picture = async (name) => {
  await sleep(450);
  await app.shot(`readme-${name}`);
  writeFileSync(join(out, `${name}.png`), readFileSync(join(shots, `readme-${name}.png`)));
  console.log(name);
};
await scheme('dark');
await size(1120, 690);

// ---------------------------------------------------------------- A made-up way from Hamburg to Virginia
const HOPS = [
  ['home', null, 'router.home', 0.9, 0, null],
  ['provider', 'Bluewave', 'hh-access-4.bluewave.example', 7.8, 0, ['Hamburg', 'DE', 53.55, 9.99]],
  ['provider', 'Bluewave', 'core1.ham.bluewave.example', 8.6, 1, ['Hamburg', 'DE', 53.55, 9.99]],
  ['provider', 'Bluewave', 'core2.fra.bluewave.example', 15.9, 1, ['Frankfurt', 'DE', 50.11, 8.68]],
  ['exchange', 'DE-CIX Frankfurt', 'peering.fra.example', 16.4, 1, ['Frankfurt', 'DE', 50.11, 8.68]],
  ['transit', 'Northlight', 'ae7.ams2.northlight.example', 22.7, 1, ['Amsterdam', 'NL', 52.37, 4.9]],
  ['transit', 'Northlight', 'ae1.nyc4.northlight.example', 91.8, 1, ['New York', 'US', 40.71, -74.01]],
  ['target', 'Example Cloud', 'play.example.net', 98.3, 1, ['Ashburn', 'US', 39.04, -77.49]],
];
const noise = (n, i) => ((n * 37 + i * 11) % 17) / 9 + ((n * 13 + i) % 41 === 0 ? 7 : 0);
function table(lossy, seed = 0, pace = 1) {
  const lost = (n, i) => lossy && HOPS[i][4] && (n + seed) % 23 === 4;
  const rows = HOPS.map(([, , , base], i) => {
    const samples = Array.from({ length: 300 }, (_, n) => (lost(n, i) ? -1 : Math.round((base + noise(n + seed, i)) * pace * 10) / 10));
    const good = samples.filter((ms) => ms >= 0);
    const average = good.reduce((sum, ms) => sum + ms, 0) / good.length;
    return { nr: i + 1, target: i === HOPS.length - 1, ip: i ? `203.0.113.${i * 7 + 2}` : '192.168.1.1', others: [], sent: 300, received: good.length, loss: (1 - good.length / 300) * 100, best: Math.min(...good), average, worst: Math.max(...good), last: good.at(-1), jitter: 0.8, samples };
  });
  const stations = HOPS.map(([part, network, , , hit]) => ({ part, mark: lossy && hit ? 'hit' : null, network, asn: network ? 64500 : null, country: 'DE' }));
  return { round: 300, first: 1, rows, stations, names: Object.fromEntries(rows.map(({ ip }, i) => [ip, HOPS[i][2]])) };
}
const bad = { level: 'bad', title: 'Bluewave is losing packets', text: '4.3% loss from station 3 on. Your home network is fine. You reach other targets without loss.' };
const fine = (host) => ({ level: 'good', title: 'Everything is fine', text: `No packet loss to ${host}.` });
const reference = { name: 'Cloudflare', v6: false, average: 17.2, loss: 0 };
const other = { name: 'play.example.net', v6: true, average: 97.1, loss: 0 };
const places = HOPS.map(([, , , , , place]) => place && { city: place[0], country: place[1], latitude: place[2], longitude: place[3], source: 'name' });
const quiet = { close: null, stop: null, prefer: null, mini: null, locate: places, atlas: { created: null, size: 0 } };

let id = 0;
async function measure(host, data, statement) {
  await app.pretend({ ...quiet, start: { id: id++, host, ip: '203.0.113.51', v6: false, both: true, began: Date.now() - 300_000 } });
  await app.type(host);
  await app.key('Enter', 13, 0, '\r');
  await app.until(`document.querySelector('.act')`);
  await sleep(150);
  await app.feed({ ...data, statement, other, reference, next: statement.level === 'bad' ? 'outside' : null });
}
const press = (key) => app.key(key, key.toUpperCase().charCodeAt(0), 2);

await measure('play.example.net', table(true), bad);
await picture('table');
await press('2');
await picture('route');
await press('4');
await sleep(600);
await picture('map');

// ---------------------------------------------------------------- Several targets
for (const [host, seed, pace] of [['mail.example.org', 5, 0.31], ['nas.home', 9, 0.02], ['voice.example.com', 14, 0.18]]) {
  await press('1');
  await press('t');
  await app.until(`document.querySelector('h1')`);
  await measure(host, table(false, seed, pace), fine(host));
}
await press('3');
await app.until(`document.querySelectorAll('.lane').length === 4`);
await picture('board');
await press('1');
await app.js(`[...document.querySelectorAll('.choose')].find((e) => e.title === 'play.example.net').click()`);
await app.until(`document.querySelectorAll('.line').length === 8`);

// ---------------------------------------------------------------- A look from outside and the load test
const look = (country, city, network, average, loss = 0) => ({ country, city, network, loss, average });
let done;
await app.pretend({ ...quiet, outside: new Promise((resolve) => (done = resolve)) });
await app.click('.info .button');
await app.until(`document.querySelector('dialog .primary')`);
await app.click('dialog .primary');
await app.until(`document.querySelector('dialog .busy')`);
await sleep(200);
await app.feed([look('DE', 'Munich', 'Deutsche Telekom', 104.2), look('DE', 'Falkenstein', 'Hetzner', 99.8), look('NL', 'Amsterdam', 'LeaseWeb', 84.1), look('GB', 'London', 'OVH', 76.9), look('US', 'Chicago', 'Comcast', 21.3), look('JP', 'Tokyo', 'xTom', 158.4)]);
done({ level: 'good', title: 'From outside the target is fine', text: '6 of 6 places reach it without loss. So the problem is on your side or on the way from you to there.' });
await app.until(`document.querySelector('dialog .info.good')`);
await picture('outside');
await app.key('Escape', 27);
await app.until(`!document.querySelector('dialog')`);

const beat = (from, to, ms) => Array.from({ length: (to - from) * 10 }, (_, n) => [from + n / 10, ms + ((n * 7) % 11) * (ms / 60)]);
await app.pretend({ ...quiet, stop_load: null, load: new Promise((resolve) => (done = resolve)) });
await app.js(`[...document.querySelectorAll('.trigger')].find((e) => (e.getAttribute('aria-label') ?? '').includes('More')).click()`);
await app.until(`document.querySelector('.flyout')`);
await app.js(`[...document.querySelectorAll('.flyout button')].find((e) => e.textContent.includes('Load test')).click()`);
await app.until(`document.querySelector('dialog .primary')`);
await app.click('dialog .primary');
await app.until(`document.querySelector('.parts')`);
await sleep(200);
await app.feed({ part: 'idle', pings: beat(0, 4, 17), speed: null });
await app.feed({ part: 'down', pings: beat(6, 13, 34), speed: 248 });
await app.feed({ part: 'up', pings: beat(15, 23, 96), speed: 41.2 });
done({ idle: { ping: 17.4, loss: 0, speed: null }, down: { ping: 36.9, loss: 0, speed: 248.3 }, up: { ping: 104.2, loss: 0, speed: 41.2 }, statement: { level: 'bad', title: 'Under load the ping breaks down', text: 'While uploading it rises by 87 ms. Calls and games stutter then. It often helps to set up prioritization in the router or to limit large transfers.' } });
await app.until(`document.querySelector('dialog .info.bad')`);
await picture('load');
await app.key('Escape', 27);
await app.until(`!document.querySelector('dialog')`);

// ---------------------------------------------------------------- History
const began = new Date().setHours(19, 42, 0, 0) - 86_400_000;
const entry = { id: 7, host: 'play.example.net', ip: '203.0.113.51', began, ended: began + 95 * 60_000, sent: 5700, loss: 1.4, average: 99.1, trouble: 14 };
const minutes = Array.from({ length: 95 }, (_, n) => {
  const lost = (n > 38 && n < 51) || n === 70 ? 3 + (n % 5) : 0;
  return { at: began + n * 60_000, sent: 60, lost, average: 98 + ((n * 7) % 11) / 4 + lost, worst: 118 };
});
const events = [[39, 51], [70, 71]].map(([from, to]) => ({ from: began + from * 60_000, to: began + to * 60_000, statement: bad }));
await app.pretend({ ...quiet, history: [entry], past: { ...table(true), round: 5700, first: 5401, entry, minutes, events, statement: { level: 'bad', title: bad.title, text: 'For 13 minutes altogether, last at 20:52.' } } });
await press('h');
await app.until(`document.querySelector('.entry')`);
await app.click('.entry .open');
await app.until(`document.querySelectorAll('.chart li').length === 2`);
await picture('history');
await app.click('.back');
await app.click('.back');

// ---------------------------------------------------------------- Light mode, a theme, the small window
await scheme('light');
await picture('light');
await scheme('dark');
await app.pretend(null);
await app.js(`window.__TAURI_INTERNALS__.invoke('wear', { theme: 'neon-glass', mode: null })`);
await app.pretend(quiet);
await press('2');
await picture('theme');
await app.pretend(null);
await app.js(`window.__TAURI_INTERNALS__.invoke('wear', { theme: '', mode: null })`);
await press('1');
await app.send('Emulation.clearDeviceMetricsOverride');
await press('m');
await app.until(`document.querySelectorAll('.mini .row').length === 4`);
await sleep(300);
await app.send('Emulation.setDeviceMetricsOverride', { width: 380, height: 216, deviceScaleFactor: 1.5, mobile: false });
await picture('mini');
console.log('errors:', app.errors.join(' | ') || 'none');
await app.close();

// ---------------------------------------------------------------- The banner, drawn by an Edge without a window
const edge = ['C:/Program Files (x86)/Microsoft/Edge/Application/msedge.exe', 'C:/Program Files/Microsoft/Edge/Application/msedge.exe'].find(existsSync);
if (!edge) throw new Error('Microsoft Edge not found');
execFileSync(edge, ['--headless=new', '--disable-gpu', '--hide-scrollbars', '--allow-file-access-from-files', '--window-size=1600,560', '--force-device-scale-factor=1', `--user-data-dir=${join(shots, 'edge')}`, `--screenshot=${join(out, 'banner.png')}`, pathToFileURL(resolve('scripts/readme-banner.html')).href], { stdio: 'ignore' });
console.log('banner');
