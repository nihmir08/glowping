// After `npm run installer`: packs the portable version for Windows, signs it and describes both for the update.
// Needs TAURI_SIGNING_PRIVATE_KEY and TAURI_SIGNING_PRIVATE_KEY_PASSWORD. Everything ends up in target/release/bundle/upload.
//   node scripts/package.mjs [address of the downloads]
import { execFileSync } from 'node:child_process';
import { copyFileSync, existsSync, mkdirSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { begin, describe, out, release, sign, version } from './release-files.mjs';

const installer = `Glowping_${version}_x64-setup.exe`;
const portable = `Glowping_${version}_x64_portable.zip`;
const built = join(release, 'bundle', 'nsis', installer);
if (!existsSync(`${built}.sig`)) throw new Error(`${built}.sig is missing. Run \`npm run installer\` first, with the key for signing.`);

begin();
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

describe('windows', {
  'windows-x86_64': { file: installer, signature: readFileSync(`${built}.sig`, 'utf8') },
  'windows-x86_64-portable': { file: portable, signature: sign(join(out, portable)) },
});
