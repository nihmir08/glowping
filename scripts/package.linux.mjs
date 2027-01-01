// After `npm run packages`: collects the packages for Linux, signs the version for terminals and describes all of them for
// the update. Needs TAURI_SIGNING_PRIVATE_KEY and TAURI_SIGNING_PRIVATE_KEY_PASSWORD. Everything ends up in
// target/release/bundle/upload.
//   node scripts/package.linux.mjs [address of the downloads]
import { chmodSync, copyFileSync, existsSync, readFileSync, readdirSync } from 'node:fs';
import { join, resolve } from 'node:path';
import { begin, describe, out, release, sign, version } from './release-files.mjs';

begin();
/** The bundler signs what the updater can install. */
const packed = (folder, ending) => {
  const from = join(release, 'bundle', folder);
  const file = existsSync(from) && readdirSync(from).find((name) => name.includes(version) && name.endsWith(ending));
  if (!file || !existsSync(join(from, `${file}.sig`))) throw new Error(`No signed ${ending} for ${version}. Run \`npm run packages\` first, with the key for signing.`);
  copyFileSync(join(from, file), join(out, file));
  return { file, signature: readFileSync(join(from, `${file}.sig`), 'utf8') };
};
const entries = {
  'linux-x86_64-deb': packed('deb', '.deb'),
  'linux-x86_64-rpm': packed('rpm', '.rpm'),
  'linux-x86_64-appimage': packed('appimage', '.AppImage'),
};
// Without a version in its name, so that there is an address that always leads to the newest one.
const terminal = 'glowping-terminal-x64';
copyFileSync(resolve('target/x86_64-unknown-linux-musl/release/glowping-terminal'), join(out, terminal));
chmodSync(join(out, terminal), 0o755);
entries['linux-x86_64-terminal'] = { file: terminal, signature: sign(join(out, terminal)) };
describe('linux', entries);
