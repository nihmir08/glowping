// Starts a portable copy of the program with its own data folder and controls it through WebDriver, the only way into
// the webview of Linux. It runs on a GNOME desktop of its own that nobody sees, with settings of its own.
// Needs gnome-shell and WebKitWebDriver (Debian, Ubuntu: webkitgtk-webdriver or webkit2gtk-driver).
import { execFileSync, spawn } from 'node:child_process';
import { copyFileSync, existsSync, mkdirSync, readFileSync, readdirSync, rmSync, symlinkSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { basename, join, resolve } from 'node:path';
import { kde } from './desktop.kde.mjs';

// Several tests can run at the same time: each has its own number, folder, port and desktop.
const part = Number(process.env.GLOWPING_PART ?? 9);
const PORT = 9334 + part;
const DISPLAY = `glowping-${part}`;
/** Runs the program the old way, through XWayland. */
const X11 = process.env.GLOWPING_X11 === '1';
export const work = join(tmpdir(), `glowping-e2e-${part}`);
export const shots = join(tmpdir(), 'glowping-e2e-shots');
export const sleep = (ms) => new Promise((r) => setTimeout(r, ms));

const processes = () => readdirSync('/proc').filter((name) => /^\d+$/.test(name)).map(Number);
const read = (path) => {
  try {
    return readFileSync(path, 'utf8');
  } catch {
    return '';
  }
};
/** Everything that belongs to this test has its display in its environment. */
// KWin hides its environment, but not what it was started with.
const ours = () => processes().filter((pid) => pid !== process.pid && (read(`/proc/${pid}/environ`).split('\0').includes(`GLOWPING_TEST=${part}`) || read(`/proc/${pid}/cmdline`).split('\0').includes(DISPLAY)));
const kill = (pid, signal = 'SIGKILL') => {
  try {
    process.kill(pid, signal);
  } catch {}
};
const cleanUp = () => ours().forEach((pid) => kill(pid));
cleanUp();
process.on('exit', cleanUp);

// The portal for documents mounts something in there, which outlives it.
try {
  execFileSync('fusermount3', ['-uz', join(work, 'run', 'doc')], { stdio: 'ignore' });
} catch {}
try {
  execFileSync('fusermount3', ['-uz', join(work, 'run', 'gvfs')], { stdio: 'ignore' });
} catch {}
rmSync(work, { recursive: true, force: true });
mkdirSync(join(work, 'config'), { recursive: true });
mkdirSync(join(work, 'run'), { mode: 0o700 });
mkdirSync(shots, { recursive: true });
/** A copy from a package or an AppImage has to stay where it is. */
const installed = process.env.GLOWPING_INSTALLED;
const exe = installed ?? join(work, 'glowping');
const data = installed ? join(work, '.local', 'share', 'app.glowping.desktop') : join(work, 'data');
if (installed) {
  // The tests look for the files of a portable copy.
  mkdirSync(data, { recursive: true });
  symlinkSync(data, join(work, 'data'));
} else {
  copyFileSync(resolve(process.env.GLOWPING_EXE ?? 'target/release/glowping'), exe);
  writeFileSync(join(work, 'portable'), '');
}
// GNOME without its bar: the volume control asks the sound service, which asks the display that is only just starting, and
// both would wait for each other.
if (X11) {
  mkdirSync(join(work, 'share', 'gnome-shell', 'modes'), { recursive: true });
  writeFileSync(join(work, 'share', 'gnome-shell', 'modes', 'bare.json'), JSON.stringify({ parentMode: 'user', panel: { left: [], center: [], right: [] }, components: [] }));
}
// Passes on the exit code, which the driver keeps to itself.
const starter = join(work, 'start.sh');
writeFileSync(starter, `#!/bin/sh\nulimit -c unlimited\n"${exe}" "$@" 2> "${work}/log"\necho $? > "${work}/code"\n`, { mode: 0o755 });

const env = {
  ...process.env,
  GLOWPING_TEST: String(part),
  ...(!process.env.LAUT && { GLOWPING_QUIET_MESSAGES: '1' }),
  TAURI_WEBVIEW_AUTOMATION: 'true',
  HOME: work,
  XDG_CONFIG_HOME: join(work, 'config'),
  // Desktops that share this folder take each other's sockets away.
  XDG_RUNTIME_DIR: join(work, 'run'),
  XDG_SESSION_TYPE: 'wayland',
  XDG_CURRENT_DESKTOP: 'GNOME',
  LANG: 'C.UTF-8',
  ...(X11 && { XDG_DATA_DIRS: `${join(work, 'share')}:/usr/local/share:/usr/share` }),
};
for (const name of ['DISPLAY', 'WAYLAND_DISPLAY', 'DBUS_SESSION_BUS_ADDRESS']) delete env[name];

const run = (command, ...args) => execFileSync(command, args, { env, encoding: 'utf8', stdio: ['ignore', 'pipe', 'pipe'] }).trim();
/** Runs a piece of JavaScript in GNOME itself and returns its result. */
const shell = (code) => {
  const answer = run('gdbus', 'call', '--session', '-d', 'org.gnome.Shell', '-o', '/org/gnome/Shell', '-m', 'org.gnome.Shell.Eval', code);
  const [, good, , text] = answer.match(/^\((true|false), (['"])(.*)\2\)$/s) ?? [];
  const plain = text?.replaceAll(/\\(.)/gs, (_, c) => (c === 'n' ? '\n' : c));
  if (good !== 'true') throw new Error(`GNOME: ${plain ?? answer}`);
  return plain ? JSON.parse(plain) : undefined;
};
const wait = (ms) => execFileSync('sleep', [String(ms / 1000)]);
/** Instead of GNOME, if wanted. */
const plasma = process.env.GLOWPING_DESKTOP === 'KDE' ? kde({ env, run, wait, sleep, work, display: DISPLAY }) : null;
const setting = (schema, key, value) => run('gsettings', 'set', schema, key, value);

/** The desktop, with its own bus. Everything started later finds both through `env`. */
async function desktop() {
  const inner = `echo "$DBUS_SESSION_BUS_ADDRESS"; exec gnome-shell --headless ${X11 ? '--mode=bare' : '--no-x11'} --unsafe-mode --virtual-monitor 1600x1000 --wayland-display ${DISPLAY}`;
  const bus = spawn('dbus-run-session', ['--', 'sh', '-c', inner], { env, stdio: ['ignore', 'pipe', 'ignore'], detached: true });
  env.DBUS_SESSION_BUS_ADDRESS = await new Promise((done) => bus.stdout.once('data', (text) => done(String(text).split('\n')[0])));
  env.WAYLAND_DISPLAY = DISPLAY;
  for (let i = 0; i < 100; i++) {
    await sleep(100);
    try {
      if (shell('Main.layoutManager._startingUp ? 0 : 1') === 1) break;
    } catch {}
    if (i === 99) throw new Error('GNOME does not start');
  }
  shell('Main.overview.hide(); Main.welcomeDialog?.close(); 1');
  if (X11) [env.DISPLAY, env.XAUTHORITY] = ['DISPLAY', 'XAUTHORITY'].map((name) => shell(`imports.gi.GLib.getenv('${name}')`) ?? '');
  setting('org.gnome.desktop.interface', 'color-scheme', 'prefer-dark');
  // The mouse of the tests comes from there.
  setting('org.gnome.desktop.interface', 'enable-hot-corners', 'false');
  // Ubuntu brings along an extension that shows icons next to the clock.
  if (process.env.GLOWPING_ICONS === '1') {
    setting('org.gnome.shell', 'enabled-extensions', "['ubuntu-appindicators@ubuntu.com']");
    await sleep(1500);
  }
  // Without a graphics card GNOME switches them off.
  setting('org.gnome.desktop.interface', 'enable-animations', 'true');
}
await (plasma ? plasma.start() : desktop());

const WINDOW = (id) => `global.get_window_actors().map((a) => a.meta_window).find((w) => w.get_pid() === ${id})`;
const memory = (pids) => pids.reduce((sum, pid) => sum + Number(read(`/proc/${pid}/smaps_rollup`).match(/^Pss:\s+(\d+)/m)?.[1] ?? 0), 0) / 1024;
const seconds = (pids) => pids.reduce((sum, pid) => sum + (read(`/proc/${pid}/stat`).split(') ')[1]?.split(' ').slice(11, 13).map(Number).reduce((a, b) => a + b, 0) ?? 0), 0) / 100;
const family = (id) => {
  const parents = processes().map((pid) => [pid, Number(read(`/proc/${pid}/stat`).split(') ')[1]?.split(' ')[1])]);
  const found = [id];
  for (const pid of found) found.push(...parents.filter(([, parent]) => parent === pid).map(([child]) => child));
  return found;
};
/** Codes of the keys on a keyboard, as in linux/input-event-codes.h. */
const CODES = { ctrl: 29, shift: 42, home: 102, end: 107, enter: 28, tab: 15, space: 57, down: 108, escape: 1, c: 46, m: 50 };
/** Types with a keyboard that only GNOME knows: for dialogs, which are not part of the page. Keys, or a text. */
const press = (keys, text = '') =>
  shell(`(() => { const { Clutter, GLib } = imports.gi; const { PRESSED, RELEASED } = Clutter.KeyState;
    const board = global._glowpingKeys ??= Clutter.get_default_backend().get_default_seat().create_virtual_device(Clutter.InputDeviceType.KEYBOARD_DEVICE);
    const now = () => GLib.get_monotonic_time();
    for (const all of ${JSON.stringify(keys.map((all) => all.split('+').map((name) => CODES[name])))}) { for (const code of all) board.notify_key(now(), code, PRESSED); for (const code of all.reverse()) board.notify_key(now(), code, RELEASED); }
    for (const c of ${JSON.stringify(text)}) { const sign = Clutter.unicode_to_keysym(c.codePointAt(0)); board.notify_keyval(now(), sign, PRESSED); board.notify_keyval(now(), sign, RELEASED); } return 1 })()`);

/** Looks at the real window from the outside, like `window.ps1` under Windows. */
export const outside = (mode, ...rest) => {
  const given = {};
  for (let i = 0; i < rest.length; i += 2) given[rest[i].slice(1)] = rest[i + 1];
  if (plasma?.modes[mode]) return plasma.modes[mode](given);
  const window = WINDOW(given.Id);
  switch (mode) {
    case 'shape':
      for (let i = 0; i < 40 && !shell(`!!${window}`); i++) wait(50);
      return shell(`(() => { const w = ${window}, r = w.get_frame_rect(); return r.width + 'x' + r.height + ' at ' + r.x + ',' + r.y + (w.is_above() ? ' on top' : ' normal') + (w.is_maximized() ? ' maximized' : '') + (w.can_maximize() ? '' : ' no maximize button') })()`);
    case 'minimize':
      return shell(`(${window}.minimize(), 1)`);
    case 'restore':
      return shell(`(${window}.activate(global.get_current_time()), 1)`);
    case 'size':
      return shell(`(() => { const w = ${window}, r = w.get_frame_rect(); w.move_resize_frame(true, r.x, r.y, ${given.Width}, ${given.Height}); return 1 })()`);
    // A click with a mouse that only GNOME knows. 1 is the left button, 3 the right one.
    case 'mouse':
      return shell(`(() => { const { Clutter, GLib } = imports.gi; const mouse = global._glowpingMouse ??= Clutter.get_default_backend().get_default_seat().create_virtual_device(Clutter.InputDeviceType.POINTER_DEVICE); const now = () => GLib.get_monotonic_time();
        mouse.notify_absolute_motion(now(), ${given.X}, ${given.Y}); mouse.notify_button(now(), ${given.Button}, Clutter.ButtonState.PRESSED); mouse.notify_button(now(), ${given.Button}, Clutter.ButtonState.RELEASED); return 1 })()`);
    // The menu that GNOME shows for a window: its entries, or chooses one.
    case 'menu':
      return shell(`(() => { const menu = Main.wm._windowMenuManager._manager._menus?.find((m) => m.isOpen) ?? Main.wm._windowMenuManager._manager.activeMenu; if (!menu) return 'none'; const all = menu._getMenuItems().filter((i) => i.label); const pick = ${JSON.stringify(given.Pick ?? null)}; if (pick) { all.find((i) => i.label.text === pick).activate(null); menu.close(); return 1 } return all.map((i) => i.label.text).join(', ') })()`);
    case 'press':
      return press(given.Keys.split(' '));
    case 'move':
      return shell(`(${window}.move_frame(true, ${given.X}, ${given.Y}), 1)`);
    case 'usage': {
      const pids = family(given.Id);
      const before = seconds(pids);
      wait(10000);
      return `${Math.round(memory(pids))} MB in ${pids.length} processes, ${((seconds(pids) - before) * 10).toFixed(1)} % of one core`;
    }
    case 'screen':
      return run('gdbus', 'call', '--session', '-d', 'org.gnome.Shell.Screenshot', '-o', '/org/gnome/Shell/Screenshot', '-m', 'org.gnome.Shell.Screenshot.Screenshot', 'false', 'false', given.File);
    // Everything in the list of GNOME, one line each: title, text, buttons.
    case 'messages':
      return shell(`Main.messageTray.getSources().flatMap((s) => s.notifications).map((n) => [n.title, n.body ?? '', n.actions.map((a) => a.label).join()].join(' / ')).join(String.fromCharCode(10))`);
    // A click on the message with this title, or on one of its buttons.
    case 'click':
      return shell(`(() => { const n = Main.messageTray.getSources().flatMap((s) => s.notifications).find((n) => n.title === ${JSON.stringify(given.Title)}); (${JSON.stringify(given.Button ?? null)} ? n.actions.find((a) => a.label === ${JSON.stringify(given.Button ?? '')}) : n).activate(); return 1 })()`);
    // The icon next to the clock: its hint, or what is done to it. 'activate' is a click, a number an entry in its menu.
    case 'icon': {
      const all = run('gdbus', 'call', '--session', '-d', 'org.kde.StatusNotifierWatcher', '-o', '/StatusNotifierWatcher', '-m', 'org.freedesktop.DBus.Properties.Get', 'org.kde.StatusNotifierWatcher', 'RegisteredStatusNotifierItems');
      const place = all.match(/'([^'@\/]+)/)?.[1];
      if (!place) return 'none';
      const ask = (...rest) => run('gdbus', 'call', '--session', '-d', place, ...rest);
      if (given.Do === 'activate') return ask('-o', '/StatusNotifierItem', '-m', 'org.kde.StatusNotifierItem.Activate', '0', '0');
      if (given.Do) return ask('-o', '/MenuBar', '-m', 'com.canonical.dbusmenu.Event', given.Do, 'clicked', '<0>', '0');
      return [ask('-o', '/StatusNotifierItem', '-m', 'org.freedesktop.DBus.Properties.Get', 'org.kde.StatusNotifierItem', 'ToolTip').replaceAll(/\[byte[^\]]*\]|0x[0-9a-f]+,? ?/g, ''), ask('-o', '/MenuBar', '-m', 'com.canonical.dbusmenu.GetLayout', '0', '--', '-1', '[]')].join(' | ');
    }
    // What another program would get when pasting.
    case 'clipboard':
      shell(`(global._glowpingText = '', imports.gi.St.Clipboard.get_default().get_content(imports.gi.St.ClipboardType.CLIPBOARD, '${given.Type}', (_, data) => (global._glowpingText = imports.gi.GLib.base64_encode(data.get_data()))), 1)`);
      wait(700);
      return Buffer.from(shell('global._glowpingText'), 'base64').toString('latin1');
    case 'windows':
      return shell(`global.get_window_actors().map((a) => a.meta_window).map((w) => [w.get_pid(), w.get_wm_class(), w.get_title(), w.has_focus()].join(' / ')).join(' | ')`);
    // The dialog starts in the home folder, which is the one of the test. Returns the name it suggested.
    case 'save': {
      const dialog = () => shell(`global.get_window_actors().some((a) => a.meta_window.get_wm_class() === 'org.gnome.Nautilus')`);
      for (let i = 0; i < 100 && !dialog(); i++) wait(50);
      // It takes a moment until it listens to the keyboard.
      let suggested = null;
      for (let i = 0; i < 15 && !/^[^\n]+\.html$/.test(suggested); i++) {
        wait(400);
        press(['end', 'shift+home', 'ctrl+c']);
        wait(200);
        shell(`(global._glowpingText = null, imports.gi.St.Clipboard.get_default().get_text(imports.gi.St.ClipboardType.CLIPBOARD, (_, text) => (global._glowpingText = text)), 1)`);
        wait(200);
        suggested = shell('global._glowpingText');
      }
      // Another kind of file from the list next to the name, by its position.
      if (given.Kind) {
        press(['shift+tab', 'space']);
        wait(500);
        press([...Array(given.Kind).fill('down'), 'enter']);
        wait(500);
        press(['tab']);
        for (let i = 0; i < 6 && dialog(); i++) {
          wait(700);
          press(['enter']);
          wait(300);
        }
        return suggested;
      }
      press([], basename(given.File));
      wait(300);
      press(['enter']);
      return suggested;
    }
    default:
      throw new Error(`${mode} is not possible under Linux`);
  }
};

/** For trying things out by hand. */
export const environment = env;

/** Starts the program a second time with arguments and waits for it to end. */
export const again = (...args) => new Promise((done) => spawn(exe, args, { env, stdio: 'ignore' }).once('exit', done));

const KEYS = { Enter: '\uE007', Escape: '\uE00C', Tab: '\uE004', Backspace: '\uE003', Delete: '\uE017', ArrowLeft: '\uE012', ArrowUp: '\uE013', ArrowRight: '\uE014', ArrowDown: '\uE015', Home: '\uE011', End: '\uE010', ' ': ' ' };
for (let n = 1; n <= 12; n++) KEYS[`F${n}`] = String.fromCharCode(0xe030 + n);
const MODIFIERS = { 1: '\uE00A', 2: '\uE009', 8: '\uE008' };

/** In the page: answers commands in place of the core and remembers which channel listens. */
const STAND_IN = `(() => {
  const real = window.fetch.bind(window);
  const waiting = new Set();
  const own = (window.__TEST__ = { answers: {}, channel: null, index: 0, errors: [], answer(command, reply) { own.answers[command] = { reply }; for (const look of [...waiting]) look(); } });
  window.fetch = async (url, options) => {
    const command = String(url).split('/').at(-1);
    const channel = typeof options?.body === 'string' && options.body.match(/__CHANNEL__:(\\d+)/);
    if (!(command in own.answers)) return real(url, options);
    if (channel) [own.channel, own.index] = [Number(channel[1]), 0];
    while (!own.answers[command]) await new Promise((done) => { const look = () => own.answers[command] !== null && (waiting.delete(look), done()); waiting.add(look); });
    const { value, wrong } = own.answers[command].reply;
    return new Response(JSON.stringify(wrong ?? value ?? null), { headers: { 'content-type': 'application/json', 'tauri-response': wrong === undefined ? 'ok' : 'error' } });
  };
  addEventListener('error', (event) => own.errors.push(event.error?.stack ?? event.message));
  addEventListener('unhandledrejection', (event) => own.errors.push(String(event.reason?.stack ?? event.reason)));
  const log = console.error;
  console.error = (...all) => (own.errors.push(all.join(' ')), log(...all));
})()`;

/** Starts the program and connects to its page. */
export async function open(language = 'de', ...rest) {
  mkdirSync(data, { recursive: true });
  const settings = join(data, 'settings.json');
  writeFileSync(settings, JSON.stringify({ ...(existsSync(settings) && JSON.parse(readFileSync(settings, 'utf8'))), language, updates: process.env.GLOWPING_UPDATES === '1' }));
  rmSync(join(work, 'code'), { force: true });
  const driver = spawn('WebKitWebDriver', [`--port=${PORT}`, '--host=127.0.0.1'], { env, stdio: 'ignore' });
  let session = '';
  const ask = async (method, path, body) => {
    const answer = await fetch(`http://127.0.0.1:${PORT}${session}${path}`, { method, headers: { 'content-type': 'application/json' }, body: body && JSON.stringify(body) });
    const { value } = await answer.json();
    if (!answer.ok) throw new Error(`${value.error}: ${value.message}`);
    return value;
  };
  for (let i = 0; i < 100; i++) {
    if (await fetch(`http://127.0.0.1:${PORT}/status`).then((r) => r.ok, () => false)) break;
    await sleep(20);
  }
  const begun = performance.now();
  const { sessionId } = await ask('POST', '/session', { capabilities: { alwaysMatch: { 'webkitgtk:browserOptions': { binary: starter, args: rest } } } });
  session = `/session/${sessionId}`;
  await ask('POST', '/timeouts', { script: 60000 });
  const pid = ours().find((id) => read(`/proc/${id}/cmdline`).startsWith(`${exe}\0`));

  const js = async (expression) => {
    const script = `const done = arguments[arguments.length - 1]; (async () => (${expression}\n))().then((value) => done({ value }), (error) => done({ wrong: String(error?.stack ?? error) + ' ' + error }));`;
    const { value, wrong } = await ask('POST', '/execute/async', { script, args: [] });
    if (wrong) throw new Error(wrong);
    return value;
  };
  const errors = [];
  const connect = async () => {
    for (let i = 0; i < 200; i++) {
      try {
        const [first] = await ask('GET', '/window/handles');
        await ask('POST', '/window', { handle: first });
        if (await js(`!!window.__GLOWPING__ && !!document.querySelector('#app > *')`)) break;
      } catch {}
      await sleep(25);
    }
    await js(STAND_IN);
  };
  await connect();
  /** Waits until the expression is true and returns the milliseconds that took, or `null`. */
  const until = async (expression, limit = 8000) => {
    const from = performance.now();
    while (performance.now() - from < limit) {
      if (await js(`!!(${expression})`)) return Math.round(performance.now() - from);
      await sleep(15);
    }
    return null;
  };
  const key = async (name, _code, modifiers = 0) => {
    const held = Object.entries(MODIFIERS).filter(([bit]) => modifiers & bit).map(([, value]) => value);
    const all = [...held, KEYS[name] ?? name];
    const actions = [...all.map((value) => ({ type: 'keyDown', value })), ...all.reverse().map((value) => ({ type: 'keyUp', value }))];
    await ask('POST', '/actions', { actions: [{ type: 'key', id: 'keyboard', actions }] });
  };
  const insert = (text) => js(`document.execCommand('insertText', false, ${JSON.stringify(text)})`);
  const type = async (text) => {
    await js(`document.querySelector('input').select()`);
    await insert(text);
  };
  const click = (selector) => js(`document.querySelector(${JSON.stringify(selector)}).click()`);
  const shot = async (name) => writeFileSync(join(shots, `${name}.png`), Buffer.from(await ask('GET', '/screenshot'), 'base64'));
  /** Puts the test in place of the core for the given commands. An answer can be a promise; an `Error` is what the command fails with. */
  const pretend = async (answers) => {
    await js(`(window.__TEST__.answers = Object.fromEntries(${JSON.stringify(Object.keys(answers ?? {}))}.map((name) => [name, null])), 0)`);
    for (const [command, answer] of Object.entries(answers ?? {})) {
      const pass = (reply) => js(`(window.__TEST__.answer(${JSON.stringify(command)}, ${JSON.stringify(reply instanceof Error ? { wrong: reply.message } : { value: reply ?? null })}), 0)`);
      if (answer instanceof Promise) void answer.then(pass);
      else await pass(answer);
    }
  };
  const feed = async (message) => {
    await until(`window.__TEST__.channel !== null`, 2000);
    await js(`(window.__TAURI_INTERNALS__.runCallback(window.__TEST__.channel, { index: window.__TEST__.index++, message: ${JSON.stringify(message)} }), 0)`);
  };
  /** The few commands of the debug port of Windows that the tests use directly. */
  let usual;
  const send = async (method, params = {}) => {
    const size = async (width, height) => {
      outside('size', '-Id', pid, '-Width', width, '-Height', height);
      await until(`innerWidth === ${width} && innerHeight === ${height}`, 2000);
    };
    if (method === 'Input.insertText') return insert(params.text);
    if (method === 'Emulation.setDeviceMetricsOverride') {
      usual ??= await js('[innerWidth, innerHeight]');
      return size(params.width, params.height);
    }
    if (method === 'Emulation.clearDeviceMetricsOverride') return usual && size(...usual);
    if (method === 'Emulation.setEmulatedMedia') {
      const { name, value } = params.features[0];
      if (plasma) {
        if (name === 'prefers-color-scheme') plasma.scheme(value === 'dark');
      } else if (name === 'prefers-color-scheme') setting('org.gnome.desktop.interface', 'color-scheme', value === 'light' ? 'prefer-light' : 'prefer-dark');
      else setting('org.gnome.desktop.interface', 'enable-animations', value === 'reduce' ? 'false' : 'true');
      return until(`matchMedia('(${name}: ${value})').matches`, 2000);
    }
    throw new Error(`${method} is not possible under Linux`);
  };
  const alive = () => existsSync(`/proc/${pid}`);
  const gone = (async () => {
    while (!existsSync(join(work, 'code'))) await sleep(50);
    return Number(read(join(work, 'code')));
  })();
  const gather = async () => errors.push(...(await js(`window.__TEST__.errors.splice(0)`).catch(() => [])));
  const shut = () => js(`(setTimeout(() => window.__TAURI_INTERNALS__.invoke('plugin:window|close'), 0), 0)`);
  /** Closes the window while the program goes on. Returns whether the page is really gone. */
  const hide = async () => {
    // The page may be gone before it has answered.
    await shut().catch(() => {});
    for (let i = 0; i < 100; i++) {
      await sleep(50);
      if (!outside('windows').includes(`${pid} / `)) return alive();
    }
    return false;
  };
  const close = async () => {
    await shut().catch(() => {});
    const code = await Promise.race([gone, sleep(5000).then(() => 'still running')]);
    if (code === 'still running') kill(pid);
    driver.kill('SIGKILL');
    await sleep(200);
    return code;
  };
  return { js, until, pretend, feed, connect, hide, gone, key, type, click, shot, close, send, begun, pid, gather, get errors() { return errors; } };
}
