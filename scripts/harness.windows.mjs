// Starts a portable copy of the program with its own data folder and controls it through the debug port of its webview.
// It runs on a hidden desktop (see `hidden.ps1`), so testing never disturbs whoever is working on this computer.
import { execFileSync, spawn } from 'node:child_process';
import { copyFileSync, existsSync, mkdirSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join, resolve } from 'node:path';

// Several tests can run at the same time: each has its own number, folder, debug port and hidden desktop.
const part = Number(process.env.GLOWPING_PART ?? 9);
const PORT = 9234 + part;
process.env.GLOWPING_DESKTOP = `GlowpingTest${part}`;
export const work = join(tmpdir(), `glowping-e2e-${part}`);
export const shots = join(tmpdir(), 'glowping-e2e-shots');
export const sleep = (ms) => new Promise((r) => setTimeout(r, ms));

rmSync(work, { recursive: true, force: true });
mkdirSync(work, { recursive: true });
mkdirSync(shots, { recursive: true });
const exe = join(work, 'glowping.exe');
copyFileSync(resolve(process.env.GLOWPING_EXE ?? 'target/release/glowping.exe'), exe);
writeFileSync(join(work, 'portable'), '');

const powershell = (script, ...rest) => ['-NoProfile', '-ExecutionPolicy', 'Bypass', '-File', resolve('scripts', script), ...rest.map(String)];

/** Looks at the real window from the outside (see `window.ps1`). */
export const outside = (mode, ...rest) => execFileSync('powershell', powershell('window.ps1', '-Mode', mode, ...rest), { encoding: 'utf8' }).trim();

let running;
process.on('exit', () => {
  try {
    if (running) process.kill(running);
  } catch {}
});

/** Starts the program a second time with arguments and waits for it to end. */
export const again = (...args) => new Promise((done) => spawn('powershell', powershell('hidden.ps1', exe, ...args)).once('exit', done));

/** Starts the program and connects to its page. */
export async function open(language = 'de', ...rest) {
  mkdirSync(join(work, 'data'), { recursive: true });
  const settings = join(work, 'data', 'settings.json');
  writeFileSync(settings, JSON.stringify({ ...(existsSync(settings) && JSON.parse(readFileSync(settings, 'utf8'))), language, updates: process.env.GLOWPING_UPDATES === '1' }));
  const begun = performance.now();
  const args = `--remote-debugging-port=${PORT}`;
  const shell = spawn('powershell', powershell('hidden.ps1', exe, ...rest), { env: { ...process.env, WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS: args, GLOWPING_QUIET_MESSAGES: '1' } });
  const gone = new Promise((done) => shell.once('exit', done));
  const pid = await new Promise((done, fail) => (shell.stdout.once('data', (id) => done(parseInt(id))), shell.stderr.once('data', (text) => fail(new Error(String(text))))));
  running = pid;
  let socket;
  let next = 0;
  const waiting = new Map();
  const errors = [];
  const send = (method, params = {}) =>
    new Promise((done) => {
      waiting.set(++next, done);
      socket.send(JSON.stringify({ id: next, method, params }));
    });
  const pages = () => fetch(`http://127.0.0.1:${PORT}/json`).then((r) => r.json()).then((list) => list.filter((p) => p.type === 'page' && !p.url.startsWith('about:'))).catch(() => []);
  /** To the page of the window; once more after there was none for a while. */
  const connect = async () => {
    let page;
    for (let i = 0; !page && i < 200; i++) {
      await sleep(25);
      [page] = await pages();
    }
    if (!page) throw new Error('The page of the program does not appear');
    socket = new WebSocket(page.webSocketDebuggerUrl);
    await new Promise((done, fail) => ((socket.onopen = done), (socket.onerror = fail)));
    socket.onmessage = ({ data }) => {
      const message = JSON.parse(data);
      if (message.method === 'Runtime.exceptionThrown') errors.push(message.params.exceptionDetails.exception?.description ?? message.params.exceptionDetails.text);
      if (message.method === 'Runtime.consoleAPICalled' && message.params.type === 'error') errors.push(message.params.args.map((a) => a.value ?? a.description).join(' '));
      if (message.method === 'Fetch.requestPaused') answer(message.params);
      waiting.get(message.id)?.(message);
      waiting.delete(message.id);
    };
    await send('Runtime.enable');
  };
  await connect();
  const js = async (expression) => {
    const { result } = await send('Runtime.evaluate', { expression, awaitPromise: true, returnByValue: true });
    if (result.exceptionDetails) throw new Error(result.exceptionDetails.exception?.description ?? result.exceptionDetails.text);
    return result.result.value;
  };
  /** Waits until the expression is true and returns the milliseconds that took, or `null`. */
  const until = async (expression, limit = 8000) => {
    const from = performance.now();
    while (performance.now() - from < limit) {
      if (await js(`!!(${expression})`)) return Math.round(performance.now() - from);
      await sleep(15);
    }
    return null;
  };
  const key = async (name, code, modifiers = 0, text = undefined) => {
    await send('Input.dispatchKeyEvent', { type: 'keyDown', key: name, code: name, windowsVirtualKeyCode: code, modifiers, text });
    await send('Input.dispatchKeyEvent', { type: 'keyUp', key: name, code: name, windowsVirtualKeyCode: code, modifiers });
  };
  const type = async (text) => {
    await js(`document.querySelector('input').select()`);
    await send('Input.insertText', { text });
  };
  const click = (selector) => js(`document.querySelector(${JSON.stringify(selector)}).click()`);
  const shot = async (name) => {
    // Windows paints the background itself, which a screenshot of the page does not contain.
    await js(`document.documentElement.style.background = matchMedia('(prefers-color-scheme: dark)').matches ? '#202022' : '#f3f3f3'`);
    const { result } = await send('Page.captureScreenshot', { format: 'png' });
    writeFileSync(join(shots, `${name}.png`), Buffer.from(result.data, 'base64'));
    await js(`document.documentElement.style.background = ''`);
  };
  /** Puts the test in place of the core for the given commands. `feed` passes made-up results to the last one that listens. An answer can be a promise; an `Error` is what the command fails with. */
  let channel;
  let replies = {};
  const answer = async ({ requestId, request }) => {
    if (request.method === 'OPTIONS') return send('Fetch.continueRequest', { requestId });
    const command = request.url.split('/').at(-1);
    const found = request.postData?.match(/__CHANNEL__:(\d+)/);
    if (found) channel = { id: Number(found[1]), index: 0 };
    const reply = await replies[command];
    const wrong = reply instanceof Error;
    const responseHeaders = Object.entries({ 'content-type': 'application/json', 'tauri-response': wrong ? 'error' : 'ok', 'access-control-allow-origin': '*', 'access-control-expose-headers': '*' }).map(([name, value]) => ({ name, value }));
    return send('Fetch.fulfillRequest', { requestId, responseCode: 200, responseHeaders, body: Buffer.from(JSON.stringify(wrong ? reply.message : reply)).toString('base64') });
  };
  const pretend = (answers) => {
    replies = answers ?? {};
    return send(answers ? 'Fetch.enable' : 'Fetch.disable', answers ? { patterns: Object.keys(answers).map((command) => ({ urlPattern: `*ipc.localhost/${command}` })) } : {});
  };
  const feed = async (message) => {
    for (let i = 0; !channel && i < 100; i++) await sleep(20);
    await js(`window.__TAURI_INTERNALS__.runCallback(${channel.id}, ${JSON.stringify({ index: channel.index++, message })})`);
  };
  const shut = () => js(`setTimeout(() => window.__TAURI_INTERNALS__.invoke('plugin:window|close'), 0), 0`);
  /** Closes the window while the program goes on. Returns whether the page is really gone. */
  const hide = async () => {
    await shut();
    for (let i = 0; i < 100; i++) {
      await sleep(50);
      if (!(await pages()).length) return true;
    }
    return false;
  };
  const close = async () => {
    await shut();
    const code = await Promise.race([gone, sleep(5000).then(() => 'still running')]);
    if (code === 'still running') process.kill(pid);
    running = undefined;
    socket.close();
    await sleep(400);
    return code;
  };
  return { js, until, pretend, feed, connect, hide, gone, key, type, click, shot, close, send, errors, begun, pid };
}
