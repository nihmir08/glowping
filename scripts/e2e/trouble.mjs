// Shows made-up trouble: table, route, board, picture, history.
import { writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { linux, open, outside, shots, sleep } from '../harness.mjs';
import { count, finish, menuOf, ok, rows, stations, statement, table, trouble } from './common.mjs';

const app = await open();
const menu = menuOf(app);
await app.until(`document.querySelector('h1')`);

await app.pretend({ start: { id: 0, host: 'example.org', ip: '203.0.113.6', v6: false, both: true, began: Date.now() }, stop: null, close: null });
await app.type('example.org');
await app.key('Enter', 13, 0, '\r');
await app.until(`document.querySelector('input').value === 'example.org'`, 1000);
await app.feed({ ...table, statement: trouble, other: { name: 'GitHub', v6: true, average: 12.5, loss: 0 }, reference: { name: 'Cloudflare', v6: false, average: 12.5, loss: 6 } });
ok('trouble is shown', (await app.until(`${statement} === 'Vodafone verliert Pakete' && document.querySelector('.info').classList.contains('bad')`, 1000)) !== null);
ok('loss that matters is red, the rest is not', (await app.js(`[...document.querySelectorAll('.line .c2')].map((e) => e.classList.contains('hit') ? 1 : 0).join('')`)) === '001111');
await app.js(`document.querySelectorAll('.line')[2].click()`);
await sleep(300);
await app.shot('loss');
await app.js(`document.querySelectorAll('.line')[2].click()`);

// The same as a route.
await app.key('2', 50, 2);
ok('Ctrl+2 draws the route', (await app.until(`document.querySelectorAll('.hop').length === 6`, 1000)) !== null);
const zones = await app.js(`[...document.querySelectorAll('.zone b')].map((e) => e.textContent).join()`);
ok('the route is divided into networks', zones === 'Zuhause,Vodafone,DE-CIX Frankfurt,Arelion,GitHub', zones);
ok('the line changes its color where the loss begins', (await app.js(`[...document.querySelectorAll('.hop')].map((e) => (e.classList.contains('broken') ? 1 : 0) + (e.querySelector('.begins') ? '!' : '')).join('')`)) === '001!111');
await app.send('Emulation.setEmulatedMedia', { features: [{ name: 'prefers-reduced-motion', value: 'no-preference' }] });
const next = (round, ms) => ({ ...table, round, first: round, rows: rows.map((row) => ({ ...row, samples: [ms] })), statement: trouble, other: null, reference: null });
await app.feed(next(301, 20));
const flying = (selector) => `getComputedStyle(document.querySelector('${selector}')).opacity > 0`;
ok('packets travel along the line', (await app.until(flying('.packet:not(.lost)'), 500)) !== null && !(await app.js(flying('.packet.lost'))));
await app.feed(next(302, -1));
ok('a lost one as well', (await app.until(flying('.packet.lost'), 500)) !== null);
await sleep(300);
await app.shot('route');
await app.js(`document.querySelectorAll('.hop')[2].click()`);
ok('a click shows the station below', (await app.until(`document.querySelector('.below .head').textContent.includes('203.0.113.3') && document.querySelectorAll('.below .button').length === 2`, 500)) !== null);
await app.js(`document.querySelectorAll('.hop')[2].click()`);
ok('a second click shows the target again', (await app.until(`document.querySelector('.below b').textContent === 'example.org'`, 500)) !== null);
await app.key('1', 49, 2);
ok('Ctrl+1 brings the table back', (await app.until(`${count} === 6`, 500)) !== null);

// A second target without trouble next to it.
await app.pretend({ start: { id: 1, host: 'example.net', ip: '203.0.113.9', v6: false, both: false, began: Date.now() }, stop: null, close: null });
await app.key('t', 84, 2);
await app.until(`document.querySelector('h1')`, 1000);
await app.type('example.net');
await app.key('Enter', 13, 0, '\r');
await app.until(`document.querySelector('input')?.value === 'example.net'`, 1000);
await app.feed({ ...table, rows: rows.map((row) => ({ ...row, loss: 0, samples: row.samples.map(Math.abs) })), stations: stations.map((station) => ({ ...station, mark: null })), statement: { level: 'good', title: 'Alles in Ordnung', text: 'Kein Paketverlust bis example.net.' }, other: null, reference: null });
await app.key('3', 51, 2);
await app.until(`document.querySelectorAll('.lane').length === 2`, 1000);
const summary = await app.js(`document.querySelector('.info p').innerText.replaceAll('\\n', ' ')`);
ok('the board says who is affected', summary.startsWith('Vodafone verliert Pakete Betroffen: example.org. 7,5 % Verlust ab Station 3.'), summary);
ok('and marks only that one', (await app.js(`[...document.querySelectorAll('.lane')].map((e) => e.querySelector('.dot').className.match(/is-\\w+/)?.[0] + !!e.querySelector('.hit')).join()`)) === 'is-badtrue,is-goodfalse');
await sleep(200);
await app.shot('board-trouble');
await app.key('m', 77, 2);
await app.until(`document.querySelectorAll('.mini .row').length === 2`, 2000);
await sleep(200);
await app.shot('mini-trouble');
await app.js(`document.querySelector('.mini .who').dispatchEvent(new MouseEvent('mousedown', { bubbles: true, button: 0, detail: 2 }))`);
ok('a double click leaves the small window', (await app.until(`document.querySelectorAll('.lane').length === 2`, 2000)) !== null);
await app.click('.lane:nth-child(2) .tools button:last-child');
await app.until(`document.querySelectorAll('.lane').length === 1`, 500);
await app.key('1', 49, 2);
await app.until(`${count} === 6`, 500);

// The picture must not give away the own line.
await app.js(`(() => {
  window.drawn = [];
  const real = CanvasRenderingContext2D.prototype.fillText;
  CanvasRenderingContext2D.prototype.fillText = function (text, ...rest) { window.drawn.push(text); return real.call(this, text, ...rest) };
  navigator.clipboard.write = async ([item]) => { const blob = await item.getType('image/png'); window.picture = await new Promise((done) => { const r = new FileReader(); r.onload = () => done(r.result); r.readAsDataURL(blob) }) };
})()`);
await menu('Teilen');
await app.shot('share');
await app.key('Escape', 27);
ok('Escape closes the menu', (await app.until(`!document.querySelector('.flyout')`, 500)) !== null);
await app.js(`document.querySelector('.trigger').blur()`);
await menu('Teilen', 'Als Bild');
if (linux) {
  // There the picture goes through the core, so this looks into the real clipboard.
  await app.until(`document.querySelector('.notice')`, 3000);
  const picture = Buffer.from(outside('clipboard', '-Type', 'image/png'), 'latin1');
  await app.js(`(window.picture = ${JSON.stringify(`data:image/png;base64,${picture.toString('base64')}`)}, 0)`);
}
ok('copies a picture', (await app.until(`window.picture?.length > 20000 && document.querySelector('.notice')?.textContent.includes('Zwischenablage')`, 3000)) !== null, await app.js(`JSON.stringify([window.picture?.length, document.querySelector('.notice')?.textContent, !!document.querySelector('.flyout')])`));
const drawn = await app.js('window.drawn.join("|")');
ok('the picture hides the own addresses', !/203\.0\.113\.[12]\b|router\.example|secret-line/.test(drawn) && drawn.includes('203.0.113.3') && drawn.includes('|Heimnetz|'));
writeFileSync(join(shots, 'picture.png'), Buffer.from((await app.js(`window.picture ?? ''`)).split(',')[1] ?? '', 'base64'));

// The same trouble in the history.
const began = new Date().setHours(20, 5, 0, 0) - 86_400_000;
const entry = { id: 7, host: 'example.org', ip: '203.0.113.6', wireless: false, began, ended: began + 95 * 60_000, sent: 5700, loss: 2.1, average: 25.4, trouble: 14 };
const minutes = Array.from({ length: 95 }, (_, n) => {
  const lost = (n > 30 && n < 42) || n === 70 ? 4 + (n % 5) : n % 29 === 0 ? 1 : 0;
  return { at: began + n * 60_000, sent: 60, lost, average: 23 + ((n * 7) % 11) / 2 + lost, worst: 40 };
});
const events = [[31, 42], [70, 71]].map(([from, to]) => ({ from: began + from * 60_000, to: began + to * 60_000, statement: trouble }));
await app.pretend({ close: null, history: [entry, { ...entry, id: 6, host: 'heise.de', trouble: 0, loss: 0, began: began - 3_600_000, ended: began - 3_000_000 }], past: { ...table, round: 5700, first: 5401, entry, minutes, events, statement: { level: 'bad', title: 'Vodafone verliert Pakete', text: 'Insgesamt 12 Minuten lang, zuletzt um 21:16 Uhr.' } } });
await app.key('h', 72, 2);
ok('history lists measurements by day', (await app.until(`document.querySelectorAll('.entry').length === 2 && document.querySelector('h2')?.textContent === 'Gestern'`, 1000)) !== null, await app.js(`document.querySelector('.entry')?.innerText.replaceAll('\\n', ' ')`));
await app.shot('history');
await app.click('.entry .open');
ok('a past measurement shows when something was wrong', (await app.until(`document.querySelectorAll('.chart li').length === 2 && ${count} === 6`, 1500)) !== null, await app.js(`document.querySelector('.chart li')?.innerText.replaceAll('\\n', ' ')`));
await sleep(300);
await app.shot('past');

// ---------------------------------------------------------------- A newer version
await app.key(',', 188, 2);
await app.until(`document.querySelector('h1')?.textContent === 'Einstellungen'`, 1000);
const look = () => app.js(`[...document.querySelectorAll('.page .button')].find((e) => e.textContent === 'Nach Updates suchen').click()`);
const about = `[...document.querySelectorAll('.words')].at(-1).innerText`;
await app.pretend({ look_for_update: null });
await look();
ok('says if there is no newer version', (await app.until(`${about}.includes('Du hast die neueste Version.')`, 1000)) !== null, await app.js(about));
await app.pretend({ look_for_update: new Error('offline') });
await look();
ok('and if that could not be found out', (await app.until(`${about}.includes('GitHub ist gerade nicht erreichbar.')`, 1000)) !== null);
let refuse;
const notes = 'First sentence.\n\n- **Faster** everywhere\n- A `new` view\n';
await app.pretend({ look_for_update: { version: '9.8.7', notes }, install_update: new Promise((done) => (refuse = done)) });
await look();
ok('shows what a newer version brings', (await app.until(`document.querySelector('dialog h2')?.textContent === 'Glowping 9.8.7 ist da'`, 1000)) !== null && (await app.js(`[...document.querySelectorAll('.notes .point')].map((e) => e.textContent).join()`)) === 'Faster everywhere,A new view');
await sleep(300);
await app.shot('update');
await app.click('dialog .primary');
await app.until(`document.querySelector('dialog progress')`, 1000);
await sleep(200);
await app.feed({ done: 3_000_000, total: 5_000_000 });
await app.key('Escape', 27);
ok('cannot be closed while installing', (await app.until(`document.querySelector('dialog progress')?.value === 0.6`, 1000)) !== null && (await app.js(`[...document.querySelectorAll('dialog button')].every((e) => e.disabled)`)));
refuse(new Error('locked'));
ok('and explains what went wrong', (await app.until(`document.querySelector('dialog .problem')?.textContent.startsWith('Glowping darf in seinen Ordner nicht schreiben.')`, 1000)) !== null);
await app.key('Escape', 27);
ok('the title bar keeps reminding of it', (await app.until(`!document.querySelector('dialog') && document.querySelector('.newer')?.textContent.endsWith('Update')`, 1000)) !== null);
await app.shot('update-later');
await app.pretend(null);

ok('no errors in the page', app.errors.length === 0, app.errors.join(' | ') || 'none');
await app.close();

finish();
