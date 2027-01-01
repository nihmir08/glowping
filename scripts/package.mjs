// After `npm run installer`: packs the portable version, signs it and describes both for the update (latest.json).
// Needs TAURI_SIGNING_PRIVATE_KEY and TAURI_SIGNING_PRIVATE_KEY_PASSWORD. Everything ends up in target/release/bundle/upload.
//   node scripts/package.mjs [address of the downloads]
import { execFileSync } from 'node:child_process';
import { copyFileSync, existsSync, mkdirSync, readFileSync, rmSync, statSync, writeFileSync } from 'node:fs';
import { join, resolve } from 'node:path';

const { version } = JSON.parse(readFileSync('package.json', 'utf8'));
const downloads = process.argv[2] ?? `https://github.com/nihmir08/glowping/releases/download/v${version}`;
const release = resolve('target/release');
const out = join(release, 'bundle', 'upload');
const installer = `Glowping_${version}_x64-setup.exe`;
const portable = `Glowping_${version}_x64_portable.zip`;
const built = join(release, 'bundle', 'nsis', installer);
if (!existsSync(`${built}.sig`)) throw new Error(`${built}.sig is missing. Run \`npm run installer\` first, with the key for signing.`);

rmSync(out, { recursive: true, force: true });
const stage = join(out, 'Glowping');
mkdirSync(stage, { recursive: true });
copyFileSync(join(release, 'glowping.exe'), join(stage, 'glowping.exe'));
copyFileSync(join(release, 'glowping-console.exe'), join(stage, 'glowping.com'));
writeFileSync(join(stage, 'portable'), 'As long as this file sits next to glowping.exe, everything stays in the folder "data" beside it.\r\n');
writeFileSync(
  join(stage, 'README.txt'),
  [
    `Glowping ${version}, portable version`,
    '',
    'Start glowping.exe. Settings and history stay in the folder "data" next to the program; nothing is left on the',
    'computer itself. To take it with you, copy the whole folder.',
    '',
    'Put the folder somewhere you can write to (not under "C:\\Program Files"). Updates are installed by a click.',
    '',
    'In a terminal, "glowping github.com --report" prints a table instead of opening the window. That is what the',
    'small glowping.com is for.',
    '',
    'Glowping draws its window with Microsoft WebView2. Windows 11 includes it; on Windows 10 it is usually present,',
    'otherwise Microsoft offers the installer ("WebView2 Runtime").',
    '',
  ].join('\r\n'),
);
// Windows ships Compress-Archive; that way packing needs no further tool.
execFileSync('powershell.exe', ['-NoProfile', '-NonInteractive', '-Command', `Compress-Archive -Path '${stage}' -DestinationPath '${join(out, portable)}' -Force`], { stdio: 'inherit' });
rmSync(stage, { recursive: true, force: true });
copyFileSync(built, join(out, installer));

execFileSync(process.execPath, ['node_modules/@tauri-apps/cli/tauri.js', 'signer', 'sign', '--app-version', version, join(out, portable)], { stdio: ['ignore', 'ignore', 'inherit'] });
const entry = (file, signature) => ({ signature: readFileSync(signature, 'utf8'), url: `${downloads}/${file}` });
const latest = {
  version,
  notes: execFileSync(process.execPath, ['scripts/release-notes.mjs', version], { encoding: 'utf8' }).trim(),
  pub_date: new Date().toISOString(),
  platforms: {
    'windows-x86_64': entry(installer, `${built}.sig`),
    'windows-x86_64-portable': entry(portable, join(out, `${portable}.sig`)),
  },
};
rmSync(join(out, `${portable}.sig`));
writeFileSync(join(out, 'latest.json'), JSON.stringify(latest, null, 2));
for (const file of [installer, portable]) console.log(`${file} (${(statSync(join(out, file)).size / 1024 / 1024).toFixed(1)} MB)`);
console.log(out);
