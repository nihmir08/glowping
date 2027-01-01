// Measures for real: start page, route, verdict, history, language, restart.
import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { linux, open, outside, places, plasma, sleep, work } from '../harness.mjs';
import { button, cell, count, finish, last, menuOf, ok, statement } from './common.mjs';

let app = await open();
const menu = menuOf(app);
ok('start page appears', (await app.until(`document.querySelector('h1')?.textContent === 'Welches Ziel möchtest du prüfen?'`)) !== null, `${Math.round(performance.now() - app.begun)} ms incl. debugger`);
ok('cursor is in the field', await app.js(`document.activeElement?.tagName === 'INPUT'`));
ok('nothing measures by itself', (await app.js(count)) === 0);
ok('suggestions on the first start', (await app.js(`document.querySelectorAll('.suggestion').length`)) === 3);
ok('accent color comes from the system', /^#[0-9a-f]{6}$/.test(await app.js(`document.documentElement.style.getPropertyValue('--system-accent-dark')`)));
await app.shot('start');
if (linux) {
  const radius = `getComputedStyle(document.body).borderTopLeftRadius`;
  const maximize = () => app.js(`window.__TAURI_INTERNALS__.invoke('plugin:window|toggle_maximize')`);
  ok('the corners are round', (await app.js(radius)) === '12px');
  // The old way they come from a service that this bare desktop does not have.
  if (!places) ok('only the buttons the desktop wants', (await app.js(`[...document.querySelectorAll('.controls button')].map((e) => e.getAttribute('aria-label')).join()`)) === (plasma ? 'Minimieren,Maximieren,Schließen' : 'Schließen'));
  await maximize();
  ok('maximized they are square', (await app.until(`${radius} === '0px'`, 2000)) !== null && outside('shape', '-Id', app.pid).includes('maximized'), outside('shape', '-Id', app.pid));
  await maximize();
  ok('and round again', (await app.until(`${radius} === '12px'`, 2000)) !== null);
} else {
  const [r, g, b] = outside('background', '-Id', app.pid).split(' ').map(Number);
  const dark = await app.js(`matchMedia('(prefers-color-scheme: dark)').matches`);
  ok('Windows paints the background', dark ? Math.max(r, g, b) < 100 : Math.min(r, g, b) > 180 && r + g + b < 765, `${dark ? 'dark' : 'light'}, ${r} ${g} ${b}`);
  const pressed = outside('maximize', '-Id', app.pid);
  ok('maximize button belongs to Windows and works', pressed === 'hit 9, on top True, maximized True, maximized False', pressed);
}

// ---------------------------------------------------------------- Measuring
await app.type('https://github.com/WinMTR/WinMTR-Official/');
await app.key('Enter', 13, 0, '\r');
const seen = await app.until(`${last(2)} === '0 %' && ${count} >= 3`);
ok('route is there at once', seen !== null && seen < (linux ? 1000 : 500), `${seen} ms after Enter, ${await app.js(count)} stations`);
ok('host name was taken out of the address', (await app.js(`document.querySelector('input').value`)) === 'github.com');
ok('router has a name', (await app.until(`!/^[0-9.]+$/.test(${cell(0, 1)}.split(/\\s/)[0])`, 4000)) !== null, 'name instead of address');
await sleep(6000);
const sent = [Number(await app.js(cell(0, 3))), Number(await app.js(last(3)))];
ok('counts one packet per second', sent.every((n) => n >= 6 && n <= 9), sent.join(', '));
ok('router loses nothing', (await app.js(cell(0, 2))) === '0 %', await app.js(cell(0, 2)));
ok('times have a decimal in German notation', /^\d+,\d$/.test(await app.js(last(6))), `${await app.js(last(6))} ms`);
ok('chart is drawn', await app.js(`(() => { const c = [...document.querySelectorAll('canvas')].at(-1); return c.getContext('2d').getImageData(0, 0, c.width, c.height).data.some((v) => v > 0) })()`));
await app.js(`(() => { const c = [...document.querySelectorAll('canvas')].at(-1), b = c.getBoundingClientRect(); c.dispatchEvent(new MouseEvent('mousemove', { bubbles: true, clientX: b.right - 12, clientY: b.top + 9 })) })()`);
ok('hovering shows the value', (await app.until(`/^\\d+,\\d ms, vor \\d s$/.test([...document.querySelectorAll('div')].find((e) => e.style.position === '' && getComputedStyle(e).position === 'fixed' && e.style.top)?.textContent)`, 500)) !== null);
await app.shot('measure');
ok('nothing is cut off', await app.js(`(() => { const f = document.querySelector('.frame'); return f.scrollWidth <= f.clientWidth })()`));

// ---------------------------------------------------------------- Stopping, switching, starting again
await app.click('.act');
ok('stops at once', (await app.until(`${button} === 'Starten' && document.querySelector('footer').textContent.includes('Angehalten')`, 300)) !== null);
// What was on its way still counts.
await sleep(300);
const frozen = await app.js(last(3));
await sleep(1500);
ok('table stays and stands still', (await app.js(last(3))) === frozen);
const both = await app.js(`document.querySelectorAll('.versions button').length === 2`);
await app.key('F5', 116);
ok('F5 starts again', (await app.until(`${button} === 'Stopp' && ${count} >= 3 && ${last(2)} === '0 %'`)) !== null);
if (!both) ok('github.com has no IPv6, so there is no switch', true);
await app.type('one.one.one.one');
ok('a different target turns the button into Start', (await app.until(`${button} === 'Starten'`, 300)) !== null);
await app.key('Enter', 13, 0, '\r');
ok('second target', (await app.until(`${last(1)}?.startsWith('one.one.one.one') && ${last(2)} === '0 %'`)) !== null);
// The target may answer before the stations on the way do.
ok('stations carry the name of their network', (await app.until(`[...document.querySelectorAll('.line .name')].some((e, i, all) => e.textContent === 'Cloudflare' || all.length < 3)`, 2000)) !== null, await app.js(`[...document.querySelectorAll('.line .name')].map((e) => e.textContent).join(', ')`));
ok('compares with a well-known server', (await app.until(`/^Vergleich: Quad9 \\d+,\\d ms$/.test(document.querySelector('.comparison')?.textContent.trim())`)) !== null, await app.js(`document.querySelector('.comparison')?.textContent.trim()`));
ok('says how long until the verdict', await app.js(`/^Noch \\d+ Sekunden bis zum Ergebnis/.test(document.querySelector('.info span:last-child').textContent)`));
await app.js(`navigator.clipboard.writeText = (text) => { window.copied = text; return Promise.resolve() }`);
await app.js(`[...document.querySelectorAll('.line')].at(-1).click()`);
ok('a click opens the details', (await app.until(`document.querySelector('.details dl')?.textContent.includes('AS13335')`, 500)) !== null, await app.js(`document.querySelector('.details dl')?.innerText.replaceAll('\\n', ' ')`));
ok('the details are in sight', (await app.until(`(() => { const d = document.querySelector('.details').getBoundingClientRect(), f = document.querySelector('.frame').getBoundingClientRect(); return d.bottom <= f.bottom + 1 })()`, 1500)) !== null);
await app.click('.details .button');
ok('copies the address', /^\d+\.\d+\.\d+\.\d+$/.test(await app.js('window.copied')));
ok('verdict after twenty rounds', (await app.until(`${statement} === 'Alles in Ordnung' || ${statement}?.includes('verloren')`, 20000)) !== null, await app.js(`document.querySelector('.info p').textContent`));
await app.shot('details');
await app.js(`[...document.querySelectorAll('.line')].at(-1).click()`);
ok('a second click closes them', (await app.until(`!document.querySelector('.details')`, 500)) !== null);
if (await app.js(`document.querySelectorAll('.versions button').length === 2`)) {
  await app.click('.versions button:nth-child(2)');
  ok('measures over IPv6', (await app.until(`${last(1)}?.includes(':') && ${last(2)} === '0 %' && ${count} >= 3`)) !== null, await app.js(last(1)));
  await sleep(2500);
  await app.shot('ipv6');
} else ok('IPv6 not available here', true);

// ---------------------------------------------------------------- What can go wrong
for (const [typed, message] of [['two words', 'Damit lässt sich nichts anfangen'], ['gibt-es-nicht.invalid', 'Name nicht gefunden']]) {
  await app.type(typed);
  await app.key('Enter', 13, 0, '\r');
  // Some VPNs take eleven seconds to say that they do not know a name.
  ok(`"${typed}"`, (await app.until(`${statement} === '${message}' && ${button} === 'Starten'`, 20000)) !== null, message);
}
await app.shot('problem');
await app.type('127.0.0.1');
await app.key('Enter', 13, 0, '\r');
ok('this computer itself: one row', (await app.until(`${count} === 1 && ${last(2)} === '0 %' && ${statement} === 'Misst noch'`)) !== null);

// ---------------------------------------------------------------- Language and the real history
await menu('Mehr', 'Einstellungen');
const speak = (language) => app.js(`(() => { const s = [...document.querySelectorAll('select')].find((e) => e.querySelector('[value=en]')); s.value = '${language}'; s.dispatchEvent(new Event('change', { bubbles: true })) })()`);
await app.until(`document.querySelector('select')`, 1000);
await speak('en');
ok('the language changes at once', (await app.until(`document.querySelector('h1').textContent === 'Settings'`, 1000)) !== null);
await speak('de');
await app.until(`document.querySelector('h1').textContent === 'Einstellungen'`, 1000);
await app.click('.back');
await app.key('h', 72, 2);
ok('real measurements are in the history', (await app.until(`[...document.querySelectorAll('.host')].some((e) => e.textContent === 'one.one.one.one')`, 1500)) !== null, await app.js(`[...document.querySelectorAll('.host')].map((e) => e.textContent).join(', ')`));
await app.js(`[...document.querySelectorAll('.entry')].find((e) => e.textContent.includes('one.one.one.one')).querySelector('.open').click()`);
ok('and can be opened', (await app.until(`${count} >= 3 && document.querySelector('.chart canvas')`, 1500)) !== null, await app.js(`document.querySelector('.info p')?.innerText.replaceAll('\\n', ' ')`));
await sleep(300);
await app.shot('past-short');
await app.click('.back');
await app.click('.back');

// ---------------------------------------------------------------- Narrow window, back, remembering
await app.send('Emulation.setDeviceMetricsOverride', { width: 640, height: 480, deviceScaleFactor: 1, mobile: false });
await app.type('github.com');
await app.key('Enter', 13, 0, '\r');
await app.until(`${last(1)}?.startsWith('github.com') && ${last(2)} === '0 %'`);
await sleep(1200);
ok('fits into the smallest window', await app.js(`(() => { const f = document.querySelector('.frame'); return f.scrollWidth <= f.clientWidth && document.body.scrollWidth <= innerWidth })()`));
await app.shot('narrow');
const fits = `[...document.querySelectorAll('.sheet, .frame, .lanes, .command')].every((e) => e.scrollWidth <= e.clientWidth + 1) && document.body.scrollWidth <= innerWidth`;
for (const [digit, name] of [['2', 'route'], ['3', 'board']]) {
  await app.key(digit, digit.charCodeAt(0), 2);
  await sleep(400);
  ok(`the ${name} fits as well`, await app.js(fits));
  await app.shot(`narrow-${name}`);
}
await app.key('2', 50, 2);
await app.send('Emulation.clearDeviceMetricsOverride');
await app.send('Emulation.setEmulatedMedia', { features: [{ name: 'prefers-color-scheme', value: 'light' }] });
await sleep(1200);
await app.shot('light');
await app.key('1', 49, 2);
await app.until(`${count} >= 3`, 1000);
// Wayland does not tell programs that they are minimized.
if (places) {
  outside('minimize', '-Id', app.pid);
  const quiet = Number(await app.js(last(3)));
  await sleep(2500);
  const still = Number(await app.js(last(3)));
  outside('restore', '-Id', app.pid);
  const caught = await app.until(`Number(${last(3)}) >= ${quiet + 3}`, 1500);
  ok('a minimized window rests and catches up afterwards', still - quiet <= 1 && caught !== null, `${quiet}, ${still}, then ${await app.js(last(3))}`);
}
await app.key('ArrowLeft', 37, 1);
ok('back to the start with results', (await app.until(`/\\d ms, kein Verlust/.test(document.querySelector('.entry')?.textContent)`)) !== null, await app.js(`document.querySelector('.entry').textContent.trim()`));
await app.shot('start-light');
ok('no errors in the page', app.errors.length === 0, app.errors.join(' | ') || 'none');
await app.js(`(() => { const e = [...document.querySelectorAll('.entry')].find((e) => e.textContent.includes('127.0.0.1')); e.querySelector('.remove').click() })()`);
await app.until(`![...document.querySelectorAll('.host')].some((h) => h.textContent === '127.0.0.1')`, 1000);
ok('closes cleanly', (await app.close()) === 0);
const saved = JSON.parse(readFileSync(join(work, 'data', 'recent.json'), 'utf8')).map((entry) => entry.host);
ok('recent targets are saved', saved[0] === 'github.com' && saved.includes('one.one.one.one') && !saved.includes('127.0.0.1'), saved.join(', '));

app = await open('en');
ok('English interface', (await app.until(`document.querySelector('h1')?.textContent === 'Which target do you want to check?'`)) !== null);
ok('recent targets survive the restart', (await app.js(`[...document.querySelectorAll('.host')].map((h) => h.textContent).join()`)) === saved.join());
await app.click('.entry .open');
ok('a click measures again', (await app.until(`${last(1)}?.startsWith('github.com') && ${last(2)} === '0%' && /^\\d+\\.\\d$/.test(${last(6)})`)) !== null);
await app.shot('english');
const scale = await app.js('devicePixelRatio');
const before = outside('shape', '-Id', app.pid);
await app.key('m', 77, 2);
await app.until(`document.querySelector('.mini')`, 2000);
ok('closes as a small window while measuring', (await app.close()) === 0);
const [place, small2] = ['window', 'mini'].map((name) => JSON.parse(readFileSync(join(work, 'data', `${name}.json`), 'utf8')));
// Under Wayland only the desktop knows where a window is.
ok('and keeps both places', before.startsWith(`${place.width}x${place.height} at ${places ? `${place.x},${place.y}` : ''}`) && small2.width === Math.round(380 * scale), JSON.stringify([place, small2]));

finish();
