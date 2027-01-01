// Several targets: tabs, board, small window, saving.
import { existsSync, readFileSync } from 'node:fs';
import { join } from 'node:path';
import { again, linux, open, outside, places, plasma, sleep, work } from '../harness.mjs';
import { count, finish, last, menuOf, ok } from './common.mjs';

const app = await open();
const menu = menuOf(app);
await app.until(`document.querySelector('h1')`);

// ---------------------------------------------------------------- Tabs
await app.type('127.0.0.1');
await app.key('Enter', 13, 0, '\r');
await app.until(`${count} === 1 && ${last(2)} === '0 %'`);
ok('a single target has no tabs', (await app.js(`document.querySelectorAll('.tab').length`)) === 0);
await app.key('t', 84, 2);
ok('Ctrl+T opens a second tab', (await app.until(`document.querySelectorAll('.tab').length === 2 && document.activeElement?.tagName === 'INPUT'`, 1000)) !== null);
await app.type('1.1.1.1');
await app.key('Enter', 13, 0, '\r');
await app.until(`${last(1)}?.startsWith('1.1.1.1') && ${last(2)} === '0 %'`);
const code = await again('9.9.9.9');
ok('a second start adds a tab instead of a window', code === 0 && (await app.until(`document.querySelectorAll('.tab').length === 3 && ${last(1)}?.startsWith('9.9.9.9') && ${last(2)} === '0 %'`, 4000)) !== null, `exit code ${code}`);
await sleep(1200);
await app.shot('tabs');
await app.key('Tab', 9, 2);
ok('Ctrl+Tab goes round', (await app.until(`${last(1)}?.startsWith('127.0.0.1')`, 1000)) !== null);
ok('measuring went on in the background', Number(await app.js(last(3))) >= 3, await app.js(last(3)));
await app.js(`navigator.clipboard.writeText = (text) => { window.copied = text; return Promise.resolve() }`);
await app.js(`document.activeElement?.blur()`);
await app.key('c', 67, 2);
ok('Ctrl+C copies the table of WinMTR', (await app.until(`window.copied?.includes('WinMTR statistics') && window.copied.includes('127.0.0.1')`, 1500)) !== null);

// ---------------------------------------------------------------- All targets at once, and the small window
const lanes = `document.querySelectorAll('.lane').length`;
await menu('Ansicht');
await app.shot('view');
await app.key('Escape', 27);
await menu('Ansicht', 'Leitstand');
ok('the board shows all targets', (await app.until(`${lanes} === 3 && document.querySelectorAll('.tab').length === 0 && !document.querySelector('.back')`, 1000)) !== null);
ok('every target has its ping', (await app.until(`[...document.querySelectorAll('.lane .value:nth-child(4)')].every((e) => /^Ping\\s*\\d+,\\d ms$/.test(e.textContent))`, 2000)) !== null, await app.js(`[...document.querySelectorAll('.lane')].map((e) => e.innerText.replaceAll(/\\s+/g, ' ')).join(' | ')`));
await app.type('8.8.8.8');
await app.key('Enter', 13, 0, '\r');
ok('a target can be added there', (await app.until(`${lanes} === 4 && document.querySelector('.lane:last-child b').textContent === '8.8.8.8' && document.querySelector('input').value === ''`, 1000)) !== null);
await sleep(2500);
ok('all of them fit', await app.js(`(() => { const l = document.querySelector('.lanes'); return l.scrollHeight <= l.clientHeight + 1 })()`));
await app.shot('board');
await app.click('.lane:nth-child(2)');
ok('a click opens one of them', (await app.until(`${last(1)}?.startsWith('1.1.1.1') && document.querySelectorAll('.tab').length === 4`, 1000)) !== null);
await app.click('.back');
ok('back leads to the board', (await app.until(`${lanes} === 4`, 500)) !== null);
await app.click('.lane:last-child .tools button:last-child');
ok('a target can be removed there', (await app.until(`${lanes} === 3`, 500)) !== null);

const scale = await app.js('devicePixelRatio');
const full = outside('shape', '-Id', app.pid);
await app.key('m', 77, 2);
const shrunk = await app.until(`document.querySelectorAll('.mini .row').length === 3`, 2000);
const small = outside('shape', '-Id', app.pid);
// Wayland does not let programs put themselves on top. KDE does it when asked, elsewhere Glowping explains how to do it.
if (!places && !plasma) ok('says how to keep it on top', outside('messages').includes('Immer im Vordergrund'), outside('messages'));
ok('Ctrl+M makes the window small and keeps it on top', shrunk !== null && small.startsWith(`${Math.round(380 * scale)}x${Math.round(164 * scale)} `) && ((!places && !plasma) || small.includes('on top')) && (linux || small.includes('no maximize')), small);
await sleep(1300);
ok('nothing is cut off in the small window', await app.js(`(() => { const m = document.querySelector('.mini'); return m.scrollHeight <= m.clientHeight && m.scrollWidth <= m.clientWidth && document.body.scrollHeight <= innerHeight })()`), await app.js(`document.querySelector('.mini').innerText.replaceAll(/\\s+/g, ' ')`));
await app.shot('mini');
await again('127.0.0.2');
ok('the small window grows with a new target', (await app.until(`document.querySelectorAll('.mini .row').length === 4 && innerHeight === 216`, 3000)) !== null, outside('shape', '-Id', app.pid));
await app.click('.mini .tools button');
ok('and becomes the full window again', (await app.until(`${lanes} === 4`, 2000)) !== null && outside('shape', '-Id', app.pid) === full, `${full} / ${outside('shape', '-Id', app.pid)}`);
await app.click('.lane:last-child .tools button:last-child');
await app.until(`${lanes} === 3`, 500);
await app.js(`window.__TAURI_INTERNALS__.invoke('plugin:window|toggle_maximize')`);
const large = outside('shape', '-Id', app.pid);
await app.key('m', 77, 2);
await app.until(`document.querySelector('.mini')`, 2000);
const between = outside('shape', '-Id', app.pid);
await app.key('Escape', 27);
await app.until(`${lanes} === 3`, 2000);
ok('a maximized window comes back maximized', large.includes('maximized') && !between.includes('maximized') && outside('shape', '-Id', app.pid) === large, `${large} / ${between}`);
await app.js(`window.__TAURI_INTERNALS__.invoke('plugin:window|toggle_maximize')`);
ok('the chosen view is remembered', JSON.parse(readFileSync(join(work, 'data', 'settings.json'), 'utf8')).view === 'board');
await app.key('1', 49, 2);
await app.until(`${count} >= 1`, 1000);
await app.js(`[...document.querySelectorAll('.choose')].find((e) => e.title === '127.0.0.1').click()`);
await app.until(`${last(1)}?.startsWith('127.0.0.1')`, 1000);

const csv = join(work, 'bericht.csv');
// There the dialog cannot be controlled from outside yet.
if (!plasma) {
  await app.key('s', 83, 2);
  const suggested = outside('save', '-Id', app.pid, '-File', csv);
  ok('saves through the dialog of the system', (await app.until(`document.querySelector('.notice')?.textContent === 'Gespeichert'`, 4000)) !== null && readFileSync(csv, 'utf8').startsWith('\ufeffNr.;Name;'), suggested);
  ok('suggests a sensible file name', /^127\.0\.0\.1 \d{4}-\d\d-\d\d \d\d-\d\d(\.html)?$/.test(suggested), suggested);
  if (linux) {
    await app.key('s', 83, 2);
    const other = join(work, outside('save', '-Id', app.pid, '-File', '', '-Kind', 1).replace('.html', '.csv'));
    ok('another kind of file changes the ending', (await app.until(`document.querySelector('.notice')?.textContent === 'Gespeichert'`, 4000)) !== null && existsSync(other) && readFileSync(other, 'utf8').startsWith('\ufeffNr.;Name;'), other);
  }
}
await app.key('w', 87, 2);
await app.key('w', 87, 2);
ok('Ctrl+W closes tabs', (await app.until(`document.querySelectorAll('.tab').length === 0 && document.querySelector('.name')`, 1000)) !== null);
ok('no errors in the page', app.errors.length === 0, app.errors.join(' | ') || 'none');
await app.close();

finish();
