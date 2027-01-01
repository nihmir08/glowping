// Every language that comes along: switches to it and looks whether the texts fit, in a normal and in the smallest window.
import { readdirSync, readFileSync } from 'node:fs';
import { open, sleep } from '../harness.mjs';
import { count, finish, ok, rows, stations, table } from './common.mjs';

const fill = (text, values) => text.replace(/\{(\w+)\}/g, (_, name) => values[name]);
const places = [null, ['Hamburg', 53.55, 9.99], ['Hamburg', 53.55, 9.99], ['Frankfurt', 50.11, 8.68], ['Amsterdam', 52.37, 4.9], ['New York', 40.71, -74.01]].map((place) => place && { city: place[0], country: 'DE', latitude: place[1], longitude: place[2], source: 'database' });
const size = (width, height) => app.send('Emulation.setDeviceMetricsOverride', { width, height, deviceScaleFactor: 1, mobile: false });
/** What sticks out of its place: whole areas, and texts that are cut off without being meant to. */
const tight = `(() => {
  const wide = [document.body, ...document.querySelectorAll('.frame, .sheet, .command, .page, .mini, dialog .content, .lanes, .status')].filter((e) => e.scrollWidth > Math.min(e.clientWidth, innerWidth) + 1).map((e) => e.className || e.tagName);
  const cut = [...document.querySelectorAll('button, th, .head span, .c2, .c3, .c4, .c5, .c6, .c7, .c8, .c9, .c10, dialog button, .row b')].filter((e) => e.offsetParent && e.scrollWidth > e.clientWidth + 1 && getComputedStyle(e).textOverflow !== 'ellipsis').map((e) => e.textContent.trim().slice(0, 30));
  return [...wide, ...cut].join(', ');
})()`;

const app = await open('en');
await app.until(`document.querySelector('h1')`);
for (const file of readdirSync('languages').filter((name) => name.endsWith('.json'))) {
  const code = file.slice(0, -5);
  const { name, ui, core } = JSON.parse(readFileSync(`languages/${file}`, 'utf8'));
  const percent = fill(ui.percent, { value: code === 'en' ? '7.5' : '7,5' });
  const statement = { level: 'bad', title: fill(core.loss.provider, { name: 'Vodafone' }), text: [fill(core.loss.from, { loss: percent, nr: 3 }), core.loss.homeFine, core.loss.othersLossy].join(' ') };
  const problems = [];
  const look = async (what) => {
    await sleep(130);
    const found = await app.js(tight);
    if (found) problems.push(`${what}: ${found}`);
    await app.shot(`language-${code}-${what}`);
  };
  await app.pretend(null);
  await size(1120, 720);
  await app.key(',', 188, 2);
  await app.until(`document.querySelector('select option[value=${code}]')`, 2000);
  await app.js(`(() => { const s = [...document.querySelectorAll('select')].find((e) => e.querySelector('[value=en]')); s.value = '${code}'; s.dispatchEvent(new Event('change', { bubbles: true })) })()`);
  const switched = await app.until(`document.querySelector('h1').textContent === ${JSON.stringify(ui.settings)} && document.documentElement.lang === '${code}'`, 1500);
  await look('settings');
  await size(640, 480);
  await look('settings-small');
  await app.click('.back');

  await app.pretend({ start: { id: 0, host: 'example.org', ip: '203.0.113.6', v6: false, both: true, began: Date.now() }, stop: null, close: null, prefer: null, locate: places, atlas: { created: null, size: 0 } });
  await app.key('t', 84, 2);
  await app.until(`document.querySelector('h1')`, 1000);
  await look('start-small');
  await size(1120, 720);
  await look('start');
  await app.type('example.org');
  await app.key('Enter', 13, 0, '\r');
  await app.until(`document.querySelector('.act')`, 1000);
  await sleep(150);
  await app.feed({ ...table, rows, stations, statement, other: { name: 'GitHub', v6: true, average: 12.5, loss: 0 }, reference: { name: 'Cloudflare', v6: false, average: 12.5, loss: 6 }, next: 'outside' });
  await app.until(`${count} === 6`, 1000);
  for (const [digit, view] of [['1', 'table'], ['2', 'route'], ['4', 'map']]) {
    await app.key(digit, digit.charCodeAt(0), 2);
    await look(view);
    await size(640, 480);
    await look(`${view}-small`);
    await size(1120, 720);
  }
  await app.key('1', 49, 2);
  await app.click('.info .button');
  await app.until(`document.querySelector('dialog')`, 1000);
  await size(640, 480);
  await look('dialog');
  await app.key('Escape', 27);
  await app.until(`!document.querySelector('dialog')`, 1000);
  ok(`${name} fits everywhere`, switched !== null && !problems.length, problems.join(' | '));
  await app.key('w', 87, 2);
  await sleep(100);
}
ok('no errors in the page', app.errors.length === 0, app.errors.join(' | ') || 'none');
await app.close();

finish();
