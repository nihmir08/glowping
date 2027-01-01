// What the packing of both systems has in common: signing, and describing the files for the update.
import { execFileSync } from 'node:child_process';
import { mkdirSync, readFileSync, rmSync, statSync, writeFileSync } from 'node:fs';
import { join, resolve } from 'node:path';

export const { version } = JSON.parse(readFileSync('package.json', 'utf8'));
export const release = resolve('target/release');
/** Everything that ends up on the page of the release. */
export const out = join(release, 'bundle', 'upload');
/** Another address of the downloads can be given for tests. */
const downloads = process.argv[2] ?? `https://github.com/nihmir08/glowping/releases/download/v${version}`;

export function begin() {
  rmSync(out, { recursive: true, force: true });
  mkdirSync(out, { recursive: true });
}

/** Signs a file that the bundler has not signed. Needs TAURI_SIGNING_PRIVATE_KEY and TAURI_SIGNING_PRIVATE_KEY_PASSWORD. */
export function sign(path) {
  execFileSync(process.execPath, ['node_modules/@tauri-apps/cli/tauri.js', 'signer', 'sign', '--app-version', version, path], { stdio: ['ignore', 'ignore', 'inherit'] });
  const signature = readFileSync(`${path}.sig`, 'utf8');
  rmSync(`${path}.sig`);
  return signature;
}

/** Leaves the entries of this system for `latest.mjs`, which puts those of all systems together. */
export function describe(system, entries) {
  const platforms = Object.fromEntries(Object.entries(entries).map(([name, { file, signature }]) => [name, { signature, url: `${downloads}/${file}` }]));
  writeFileSync(join(out, `platforms-${system}.json`), JSON.stringify(platforms, null, 2));
  for (const { file } of Object.values(entries)) console.log(`${file} (${(statSync(join(out, file)).size / 1024 / 1024).toFixed(1)} MB)`);
  console.log(out);
}
