// What all parts of the test need: counting, finding things in the page, made-up results.
import { shots } from '../harness.mjs';

let failed = 0;
export const ok = (name, passed, detail = '') => {
  if (!passed) failed++;
  console.log(`${passed ? 'ok    ' : 'FAILED'} ${name}${detail === '' ? '' : ` (${detail})`}`);
};
export const finish = () => process.exit(failed ? 1 : 0);
process.on('uncaughtException', (error) => {
  console.log(`FAILED stopped halfway (${error.stack}). Screenshots: ${shots}`);
  process.exit(1);
});

export const cell = (row, column) => `document.querySelectorAll('.line')[${row}]?.querySelector('.c${column}')?.textContent.trim()`;
export const last = (column) => `[...document.querySelectorAll('.line')].at(-1)?.querySelector('.c${column}')?.textContent.trim()`;
export const count = `document.querySelectorAll('.line').length`;
export const button = `document.querySelector('.act')?.textContent.trim().slice(1).trim()`;
export const statement = `document.querySelector('.info b')?.textContent`;

/** Opens a menu and, if given, chooses an entry. */
export const menuOf = (app) => async (name, entry) => {
  await app.js(`[...document.querySelectorAll('.trigger')].find((e) => (e.getAttribute('aria-label') ?? e.textContent).includes('${name}')).click()`);
  await app.until(`document.querySelector('.flyout')`, 500);
  if (entry === undefined) return;
  await app.js(`[...document.querySelectorAll('.flyout button')].find((e) => e.textContent.includes('${entry}')).click()`);
};

export const spot = (part, network, mark = null) => ({ part, mark, network, asn: network ? 64500 : null, country: 'DE' });
export const stations = [spot('home', null), spot('provider', 'Vodafone', 'harmless'), spot('provider', 'Vodafone', 'hit'), spot('exchange', 'DE-CIX Frankfurt', 'hit'), spot('transit', 'Arelion', 'hit'), spot('target', 'GitHub', 'hit')];
export const rows = stations.map((station, i) => {
  const lossy = station.mark === 'hit';
  const samples = Array.from({ length: 300 }, (_, n) => (lossy && (n * 7 + i * 3) % 13 === 0 ? -1 : 4 + i * 4 + ((n * 37 + i * 11) % 7) / 2));
  return { nr: i + 1, target: i === 5, ip: `203.0.113.${i + 1}`, others: [], sent: 300, received: lossy ? 277 : 300, loss: lossy ? 7.7 : 0, best: 4 + i * 4, average: 5.5 + i * 4, worst: 7 + i * 4, last: 5 + i * 4, jitter: 1.2, samples };
});
export const table = { round: 300, first: 1, rows, stations, names: { '203.0.113.1': 'router.example', '203.0.113.2': 'secret-line.provider.example' } };
export const trouble = { level: 'bad', title: 'Vodafone verliert Pakete', text: '7,5 % Verlust ab Station 3. Dein Heimnetz ist in Ordnung. Über IPv6 kommt alles an.' };
