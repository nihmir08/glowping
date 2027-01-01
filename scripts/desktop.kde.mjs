// A KDE desktop that nobody sees, for the tests under Linux (GLOWPING_DESKTOP=KDE). KWin answers questions through small
// scripts, and prints what they say into its log. Needs plasma-workspace, kwin, spectacle and wl-clipboard; for
// pictures on a computer without a graphics card also `modprobe vgem`.
import { execFileSync, spawn } from 'node:child_process';
import { existsSync, openSync, readFileSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';

export function kde({ env, run, wait, sleep, work, display }) {
  const log = join(work, 'kwin.log');
  const calls = join(work, 'messages.json');
  let number = 0;
  const bus = (...rest) => run('gdbus', 'call', '--session', '-d', ...rest);
  /** Runs the body of a function in KWin and returns what it returns. */
  const ask = (code) => {
    const [mark, file, name] = [`<${++number}>`, join(work, `ask-${number}.js`), `glowping-ask-${number}`];
    writeFileSync(file, `print('${mark}' + JSON.stringify((() => { ${code} })() ?? null));`);
    const id = bus('org.kde.KWin', '-o', '/Scripting', '-m', 'org.kde.kwin.Scripting.loadScript', file, name).match(/\d+/)[0];
    bus('org.kde.KWin', '-o', `/Scripting/Script${id}`, '-m', 'org.kde.kwin.Script.run');
    for (let i = 0; i < 100; i++) {
      const line = readFileSync(log, 'utf8').split('\n').find((text) => text.includes(mark));
      if (line) {
        bus('org.kde.KWin', '-o', '/Scripting', '-m', 'org.kde.kwin.Scripting.unloadScript', name);
        return JSON.parse(line.slice(line.indexOf(mark) + mark.length));
      }
      wait(20);
    }
    throw new Error('KWin does not answer');
  };
  const find = (id) => `const w = workspace.windowList().find((w) => w.pid === ${id} && w.normalWindow);`;
  /** Every message that was sent so far, one line each: title, text, buttons. */
  const messages = () => {
    const sent = existsSync(calls) ? readFileSync(calls, 'utf8').split('\n').filter((line) => line.includes('"member":"Notify"')) : [];
    return sent
      .map((line) => JSON.parse(line).payload.data)
      .map(([, , , title, text, actions]) => [title, text, actions.filter((_, i) => i % 2 && actions[i]).join()].join(' / '))
      .join('\n');
  };

  async function start() {
    Object.assign(env, { XDG_CURRENT_DESKTOP: 'KDE', KDE_FULL_SESSION: 'true', KDE_SESSION_VERSION: '6', XDG_MENU_PREFIX: 'plasma-', KWIN_SCREENSHOT_NO_PERMISSION_CHECKS: '1', QT_LOGGING_RULES: 'kwin_scripting.debug=true;js.debug=true', QT_FORCE_STDERR_LOGGING: '1' });
    writeFileSync(join(env.XDG_CONFIG_HOME, 'kdeglobals'), '[General]\nAccentColor=61,174,233\nColorScheme=BreezeDark\n\n[KDE]\nLookAndFeelPackage=org.kde.breezedark.desktop\n');
    // No questions at the first start.
    writeFileSync(join(env.XDG_CONFIG_HOME, 'plasma-welcomerc'), '[General]\nLastSeenVersion=99.0.0\nShouldShow=false\n');
    const inner = `echo "$DBUS_SESSION_BUS_ADDRESS"; exec kwin_wayland --virtual --width 1600 --height 1000 --socket ${display} --no-lockscreen --no-global-shortcuts ${process.env.GLOWPING_X11 === '1' ? '--xwayland' : ''}`;
    const session = spawn('dbus-run-session', ['--', 'sh', '-c', inner], { env, stdio: ['ignore', 'pipe', openSync(log, 'w')], detached: true });
    env.DBUS_SESSION_BUS_ADDRESS = await new Promise((done) => session.stdout.once('data', (text) => done(String(text).split('\n')[0])));
    env.WAYLAND_DISPLAY = display;
    env.QT_QPA_PLATFORM = 'wayland';
    for (let i = 0; ; i++) {
      await sleep(100);
      try {
        if (ask('return 1') === 1) break;
      } catch {}
      if (i > 100) throw new Error('KWin does not start');
    }
    // Services that are only started when somebody asks for them have to find the display as well.
    run('dbus-update-activation-environment', ...Object.keys(env).filter((name) => /^(XDG_|KDE_|QT_|WAYLAND_|HOME$|LANG$|GLOWPING_TEST$)/.test(name)));
    spawn('busctl', ['--user', `--address=${env.DBUS_SESSION_BUS_ADDRESS}`, '--json=short', 'monitor', '--match', "interface='org.freedesktop.Notifications'"], { env, stdio: ['ignore', openSync(calls, 'w'), 'ignore'] });
    spawn('kded6', [], { env, stdio: 'ignore' });
    spawn('plasmashell', ['--no-respawn'], { env, stdio: 'ignore' });
    for (let i = 0; i < 100; i++) {
      await sleep(150);
      try {
        if (bus('org.freedesktop.DBus', '-o', '/org/freedesktop/DBus', '-m', 'org.freedesktop.DBus.NameHasOwner', 'org.freedesktop.Notifications').includes('true')) break;
      } catch {}
    }
    await sleep(2500);
  }

  const modes = {
    shape({ Id }) {
      for (let i = 0; i < 40 && !ask(`${find(Id)} return !!w`); i++) wait(50);
      return ask(`${find(Id)} const r = w.frameGeometry; return Math.round(r.width) + 'x' + Math.round(r.height) + ' at ' + Math.round(r.x) + ',' + Math.round(r.y) + (w.keepAbove ? ' on top' : ' normal') + (w.maximizeMode === 3 ? ' maximized' : '') + (w.maximizable ? '' : ' no maximize button')`);
    },
    windows: () => ask(`return workspace.windowList().filter((w) => w.normalWindow).map((w) => [w.pid, w.resourceClass, w.caption, w.active].join(' / ')).join(' | ')`),
    all: () => ask(`return workspace.windowList().map((w) => [w.pid, w.resourceClass, w.caption, w.frameGeometry.x, w.frameGeometry.y, w.frameGeometry.width, w.frameGeometry.height].join(' / ')).join(' | ')`),
    minimize: ({ Id }) => ask(`${find(Id)} w.minimized = true`),
    restore: ({ Id }) => ask(`${find(Id)} w.minimized = false; workspace.activeWindow = w`),
    size: ({ Id, Width, Height }) => ask(`${find(Id)} const r = w.frameGeometry; w.frameGeometry = { x: r.x, y: r.y, width: ${Width}, height: ${Height} }`),
    move: ({ Id, X, Y }) => ask(`${find(Id)} const r = w.frameGeometry; w.frameGeometry = { x: ${X}, y: ${Y}, width: r.width, height: r.height }`),
    screen: ({ File }) => run('spectacle', '-b', '-n', '-f', '-o', File),
    messages,
    clipboard: ({ Type }) => execFileSync('wl-paste', ['-t', Type], { env, maxBuffer: 1e8 }).toString('latin1'),
  };
  const scheme = (dark) => run('plasma-apply-colorscheme', dark ? 'BreezeDark' : 'BreezeLight');
  return { start, modes, scheme };
}
