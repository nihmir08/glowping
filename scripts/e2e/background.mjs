// Settings, Discord, ports and measuring without a window.
import { readFileSync } from 'node:fs';
import { createServer } from 'node:http';
import { networkInterfaces } from 'node:os';
import { join } from 'node:path';
import { again, linux, open, outside, plasma, sleep, work } from '../harness.mjs';
import { count, finish, last, menuOf, ok, statement } from './common.mjs';

const app = await open();
const menu = menuOf(app);
await app.until(`document.querySelector('h1')`);
const received = [];
const server = createServer((request, response) => {
  let text = '';
  request.on('data', (part) => (text += part)).on('end', () => {
    received.push({ url: request.url, agent: request.headers['user-agent'], body: JSON.parse(text || 'null') });
    response.writeHead(request.url === '/gone' ? 404 : 204).end();
  });
});
await new Promise((done) => server.listen(0, '127.0.0.1', done));
const { port } = server.address();
await app.key(',', 188, 2);
ok('Ctrl+, opens the settings', (await app.until(`document.querySelector('h1')?.textContent === 'Einstellungen'`, 1000)) !== null);
ok('nothing goes on in the background unless wanted', (await app.js(`[...document.querySelectorAll('[role=switch]')].map((e) => e.getAttribute('aria-checked')).join()`)) === 'false,true,false');
const allowed = await app.js(`window.__TAURI_INTERNALS__.invoke('messages_allowed')`);
ok('says so if the system shows no messages', (await app.until(`!!document.querySelector('.hint') === ${!allowed}`, 1000)) !== null, allowed ? 'it does' : 'they are switched off on this computer');
await app.shot('settings');
const hook = async (text) => {
  await app.js(`document.querySelector('form .input').select()`);
  await app.send('Input.insertText', { text });
  await app.click('form .button');
};
const said = `document.querySelector('.said')?.textContent`;
await hook('https://example.org/api/webhooks/1/abc');
ok('refuses addresses that are no webhook', (await app.until(`${said} === 'Das ist keine Webhook-Adresse von Discord.'`, 2000)) !== null);
await hook(`http://127.0.0.1:${port}/gone`);
ok('notices a webhook that is gone', (await app.until(`${said} === 'Diesen Webhook gibt es nicht mehr.'`, 4000)) !== null, await app.js(said));
await hook(`http://127.0.0.1:${port}/hook`);
ok('greets the channel', (await app.until(`${said}?.startsWith('Gesendet')`, 4000)) !== null && received.at(-1)?.body.embeds[0].title === 'Glowping ist verbunden' && received.at(-1).body.allowed_mentions.parse.length === 0, JSON.stringify(received.at(-1)?.body.embeds[0]));
await app.click('[role=switch]');
await app.until(`document.querySelector('[role=switch]').getAttribute('aria-checked') === 'true'`, 1000);
const kept = JSON.parse(readFileSync(join(work, 'data', 'settings.json'), 'utf8'));
ok('settings are saved', kept.background === true && kept.notify === true && kept.discord.endsWith('/hook'), JSON.stringify(kept));
await app.click('.back');

await menu('Mehr', 'Port testen');
await app.until(`document.querySelector('dialog')`, 1000);
ok('begins with the target if there is none', await app.js(`document.activeElement === document.querySelector('dialog input')`));
await app.send('Input.insertText', { text: '127.0.0.1' });
await app.js(`document.querySelectorAll('dialog input')[1].focus()`);
await app.send('Input.insertText', { text: `${port}, 1` });
await app.key('Enter', 13, 0, '\r');
const doors = `[...document.querySelectorAll('dialog li')].map((e) => e.querySelector('.result')?.textContent ?? '…').join(' | ')`;
ok('tells open and closed ports apart', (await app.until(`/^Offen, \\d+,\\d ms \\| Geschlossen$/.test(${doors})`, 8000)) !== null, await app.js(doors));
await app.js(`document.querySelectorAll('dialog input')[1].select()`);
await app.send('Input.insertText', { text: '70000' });
await app.key('Enter', 13, 0, '\r');
ok('knows which ports exist', (await app.until(`document.querySelector('dialog .problem')?.textContent.includes('65535')`, 1000)) !== null);
await app.shot('ports');
await app.key('Escape', 27);
ok('Escape closes the dialog', (await app.until(`!document.querySelector('dialog')`, 1000)) !== null);

// ---------------------------------------------------------------- In the background
const neighbor = Object.values(networkInterfaces()).flat().find(({ family, internal, address }) => family === 'IPv4' && !internal && address.startsWith('192.168.'))?.address.replace(/\d+$/, '253');
await app.type('127.0.0.1');
await app.key('Enter', 13, 0, '\r');
await app.until(`${count} === 1 && ${last(2)} === '0 %'`);
await app.key('t', 84, 2);
await app.until(`document.querySelector('h1')`, 1000);
await app.type(neighbor ?? '127.0.0.2');
await app.key('Enter', 13, 0, '\r');
await app.until(`${count} >= 1`);
const nobody = `${statement} === 'Unter dieser Adresse ist niemand'`;
// With a VPN Windows may change its mind about the own network.
const absent = neighbor && (await app.until(nobody, 9000)) !== null && (await app.until(`!(${nobody})`, 3000)) === null;
const name = await app.js(`window.__TAURI_INTERNALS__.invoke('plugin:app|identifier')`);
const round = Number(await app.js(`document.querySelector('.time').textContent.match(/:(\\d+)/)[1]`));
const withWindow = outside('usage', '-Id', app.pid);
ok('the window closes while measuring goes on', await app.hide());
await sleep(1500);
const without = outside('usage', '-Id', app.pid);
// Under Linux the libraries of the webview stay loaded.
ok('without a window it needs much less memory', parseInt(without) < parseInt(withWindow) / (linux ? 1.2 : 3), `${withWindow} / ${without}`);
const messages = () => outside('messages', '-App', name);
if (allowed) ok('explains once where it is', messages().includes('Glowping misst weiter'), messages());
if (absent) {
  const asked = Date.now();
  for (let i = 0; i < 60 && received.length < 3; i++) await sleep(250);
  ok('within a quarter of a minute', Date.now() - asked < 15_000, `${Date.now() - asked} ms after closing`);
  const told = received.at(-1)?.body.embeds[0];
  ok('Discord hears about trouble', told?.title === 'Unter dieser Adresse ist niemand' && told.description.startsWith(`${neighbor}, seit `), JSON.stringify(told));
  if (allowed) ok('the system as well', messages().includes('Unter dieser Adresse ist niemand'), messages().replaceAll(/\s*\n/g, ' | '));
} else ok('no free address in the own network to test messages with', true);
const exit = await again();
await app.connect();
ok('starting it again brings the window back', exit === 0 && (await app.until(`document.querySelectorAll('.tab').length === 2`, 3000)) !== null);
if (linux && !plasma) ok('the message that took the place of the icon is gone', !messages().includes('Glowping misst weiter'), messages());
ok('with everything measured meanwhile', (await app.until(`${last(1)}?.startsWith('127.0.0.1') && Number(${last(3)}) > ${round + 10}`, 3000)) !== null, `${round} s before, now ${await app.js(last(3))} packets, ${await app.js(`document.querySelector('.time').textContent`)}`);
if (!linux) ok('the maximize button works there too', outside('maximize', '-Id', app.pid) === 'hit 9, on top True, maximized True, maximized False');
await app.shot('back-again');
ok('no errors in the page', app.errors.length === 0, app.errors.join(' | ') || 'none');
await app.key(',', 188, 2);
await app.until(`document.querySelector('[role=switch]')`, 1000);
await app.click('[role=switch]');
await app.until(`document.querySelector('[role=switch]').getAttribute('aria-checked') === 'false'`, 1000);
ok('without the background it ends when closed', (await app.close()) === 0);
if (!plasma) ok('and leaves no messages behind', !messages().includes('Glowping'), messages());
server.close();

finish();
