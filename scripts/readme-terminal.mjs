// The picture of the live table for the README: the real drawing code with made-up results, in a window without a frame
// of Microsoft Edge that nobody sees. Run: node scripts/readme-terminal.mjs
import { execFileSync } from 'node:child_process';
import { existsSync, mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join, resolve } from 'node:path';
import { pathToFileURL } from 'node:url';

const edge = ['C:/Program Files (x86)/Microsoft/Edge/Application/msedge.exe', 'C:/Program Files/Microsoft/Edge/Application/msedge.exe'].find(existsSync);
if (!edge) throw new Error('Microsoft Edge not found');
const text = execFileSync('cargo', ['run', '--quiet', '--release', '-p', 'glowping-terminal', '--example', 'picture'], { encoding: 'utf8' }).trimEnd();
const STYLES = { 1: 'font-weight:600;color:#fff', 2: 'color:#8b93a1', 31: 'color:#ff7a88', 32: 'color:#6ccb5f', 33: 'color:#f7c02b' };
const html = text
  .replaceAll('&', '&amp;')
  .replaceAll('<', '&lt;')
  .replaceAll(/\x1b\[(\d+)m/g, (_, code) => (code === '0' ? '</span>' : `<span style="${STYLES[code]}">`));
const folder = mkdtempSync(join(tmpdir(), 'glowping-terminal-'));
const page = join(folder, 'page.html');
writeFileSync(page, `<!doctype html><meta charset="utf-8"><style>
  body { margin: 0; padding: 22px 26px 24px; background: #12151c; color: #d7dce5 }
  pre { margin: 0; font: 15px/23px 'Cascadia Mono', Consolas, monospace; font-variant-ligatures: none }
  .bar { display: flex; gap: 8px; margin-bottom: 18px } .bar i { width: 12px; height: 12px; border-radius: 50%; background: #2c3340 }
  .ask { color: #8b93a1 }
</style><div class="bar"><i></i><i></i><i></i></div><pre><span class="ask">$ glowping play.example.net</span>\n\n${html}</pre>`);
const lines = text.split('\n').length + 2;
const size = `1250,${22 + 30 + lines * 23 + 24}`;
execFileSync(edge, ['--headless=new', '--disable-gpu', '--hide-scrollbars', '--allow-file-access-from-files', `--window-size=${size}`, '--force-device-scale-factor=1.5', `--user-data-dir=${join(folder, 'edge')}`, `--screenshot=${resolve('docs/images/terminal.png')}`, pathToFileURL(page).href], { stdio: 'ignore' });
rmSync(folder, { recursive: true, force: true, maxRetries: 5, retryDelay: 200 });
console.log('docs/images/terminal.png');
