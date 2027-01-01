// End-to-end test of the real program. Needs an internet connection. After `npm run app`: npm run e2e
// Runs the parts in `e2e/` at the same time, each with its own copy of the program. Names of parts run only those.
import { spawn } from 'node:child_process';

const PARTS = ['measure', 'trouble', 'windows', 'background', 'extras', 'languages'];
const wanted = process.argv.slice(2).filter((name) => PARTS.includes(name));
const began = performance.now();

const run = (part) =>
  new Promise((done) => {
    let text = '';
    const test = spawn(process.execPath, [`scripts/e2e/${part}.mjs`], { env: { ...process.env, GLOWPING_PART: String(PARTS.indexOf(part)) } });
    for (const stream of [test.stdout, test.stderr]) stream.on('data', (data) => (text += data));
    test.once('exit', (code) => {
      console.log(`\n${part}, ${Math.round((performance.now() - began) / 1000)} s\n${text.trimEnd()}`);
      done({ part, code, passed: text.match(/^ok /gm)?.length ?? 0, failed: text.match(/^FAILED /gm)?.length ?? 0 });
    });
  });

// Under Linux every part needs a whole desktop, drawn without a graphics card: that is too much for all at once.
const queue = wanted.length ? wanted : [...PARTS];
const results = [];
const lane = async () => {
  while (queue.length) results.push(await run(queue.shift()));
};
await Promise.all(Array.from({ length: process.platform === 'linux' ? 3 : PARTS.length }, lane));
const sum = (key) => results.reduce((all, one) => all + one[key], 0);
const broken = results.filter(({ code }) => code !== 0).map(({ part }) => part);
console.log(`\n${sum('passed')} passed, ${sum('failed')} failed${broken.length ? ` in ${broken.join(', ')}` : ''}, ${Math.round((performance.now() - began) / 1000)} s`);
process.exit(broken.length ? 1 : 0);
