// Publishes a new version: sets the number everywhere, renews the license list, commits, tags and pushes.
// GitHub does the rest (.github/workflows/release.yml). Write a section “## <version>” in CHANGELOG.md beforehand;
// everything else has to be committed. Run in the project folder: node scripts/release.mjs 1.0.1
import { execFileSync } from 'node:child_process';
import { readFileSync, writeFileSync } from 'node:fs';

const run = (command, args, options = {}) => execFileSync(command, args, { encoding: 'utf8', stdio: ['ignore', 'pipe', 'inherit'], ...options });
const next = process.argv[2] ?? '';
if (!/^\d+\.\d+\.\d+$/.test(next)) throw new Error('Usage: node scripts/release.mjs <version>, e.g. 1.0.1');
const current = JSON.parse(readFileSync('package.json', 'utf8')).version;
const order = (version) => version.split('.').map(Number).reduce((sum, part) => sum * 100_000 + part, 0);
const first = !run('git', ['tag', '--list', 'v*']).trim();
if (order(next) < order(current) || (order(next) === order(current) && !first)) throw new Error(`${next} is not newer than ${current}`);

const dirty = run('git', ['status', '--porcelain']).split('\n').filter((line) => line && !line.endsWith('CHANGELOG.md'));
if (dirty.length) throw new Error(`Commit first:\n${dirty.join('\n')}`);
if (run('git', ['branch', '--show-current']).trim() !== 'main') throw new Error('Releases are only made from the main branch');
run('node', ['scripts/release-notes.mjs', next]);

if (next !== current) {
  const edit = (file, change) => {
    const before = readFileSync(file, 'utf8');
    const after = change(before);
    if (after === before) throw new Error(`${file}: version ${current} not found`);
    writeFileSync(file, after);
  };
  const quoted = current.replaceAll('.', '\\.');
  edit('Cargo.toml', (text) => text.replace(new RegExp(`^version = "${quoted}"`, 'm'), `version = "${next}"`));
  for (const file of ['src-tauri/tauri.conf.json', 'package.json']) edit(file, (text) => text.replace(`"version": "${current}"`, `"version": "${next}"`));
  // In the lockfile only the two entries of the project, not dependencies that happen to have the same number.
  edit('package-lock.json', (text) => {
    let n = 0;
    return text.replace(new RegExp(`"version": "${quoted}"`, 'g'), (found) => (n++ < 2 ? `"version": "${next}"` : found));
  });
  run('cargo', ['update', '--workspace', '--offline'], { stdio: 'inherit' });
}
run('node', ['scripts/licenses.mjs'], { stdio: 'inherit' });

run('git', ['add', '-A']);
if (run('git', ['status', '--porcelain']).trim()) run('git', ['commit', '-m', `Glowping ${next}`], { stdio: 'inherit' });
run('git', ['tag', `v${next}`]);
run('git', ['push', 'origin', 'main', `v${next}`], { stdio: 'inherit' });
console.log(`\nv${next} is pushed. GitHub builds it now; after that, every copy of Glowping sees the update within an hour.`);
