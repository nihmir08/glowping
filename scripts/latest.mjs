// Puts together what all systems have left behind (`platforms-*.json`): latest.json tells running copies of Glowping about
// the update. A missing entry would leave those copies without updates, so all of them have to be there.
//   node scripts/latest.mjs <folder with the files of the release>
import { execFileSync } from 'node:child_process';
import { existsSync, readFileSync, readdirSync, rmSync, writeFileSync } from 'node:fs';
import { join, resolve } from 'node:path';

const folder = resolve(process.argv[2] ?? 'target/release/bundle/upload');
const wanted = ['windows-x86_64', 'windows-x86_64-portable', 'linux-x86_64-deb', 'linux-x86_64-rpm', 'linux-x86_64-appimage', 'linux-x86_64-terminal'];
const { version } = JSON.parse(readFileSync('package.json', 'utf8'));

const parts = readdirSync(folder).filter((name) => /^platforms-.*\.json$/.test(name));
const platforms = Object.assign({}, ...parts.map((name) => JSON.parse(readFileSync(join(folder, name), 'utf8'))));
const missing = wanted.filter((name) => !platforms[name]?.signature || !existsSync(join(folder, platforms[name].url.split('/').at(-1))));
if (missing.length) throw new Error(`Nothing for ${missing.join(', ')}`);
const latest = {
  version,
  notes: execFileSync(process.execPath, ['scripts/release-notes.mjs', version], { encoding: 'utf8' }).trim(),
  pub_date: new Date().toISOString(),
  platforms,
};
writeFileSync(join(folder, 'latest.json'), JSON.stringify(latest, null, 2));
for (const name of parts) rmSync(join(folder, name));
console.log(readdirSync(folder).join('\n'));
