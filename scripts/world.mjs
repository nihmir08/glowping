// Writes the outlines for the map into src/assets/world.json: the countries of Natural Earth (public domain) in the
// version of the package world-atlas. Only needed again if that changes:
//   npm install --no-save world-atlas i18n-iso-countries && node scripts/world.mjs
//
// Format: borders as lines of steps on a grid (`x`, `y` alternating, the first pair is the start), so that neighbors
// share them; every country is a list of rings, every ring a list of lines. -1 - n means line n backwards. `names` has
// for every country its two letters, a place in the middle of its largest area, and how wide that is in degrees.
import { mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import { createRequire } from 'node:module';

const require = createRequire(process.argv[2] ?? import.meta.url);
const source = require.resolve('world-atlas/countries-50m.json');
const { numericToAlpha2 } = require('i18n-iso-countries');
const world = JSON.parse(readFileSync(source, 'utf8'));
const ANTARCTICA = '010';

const used = new Map();
const rings = world.objects.countries.geometries
  .filter(({ id }) => id !== ANTARCTICA)
  .flatMap(({ type, arcs }) => (type === 'Polygon' ? [arcs] : arcs))
  .map((polygon) => polygon.map((ring) => ring.map((arc) => {
    const line = arc < 0 ? ~arc : arc;
    if (!used.has(line)) used.set(line, used.size);
    return arc < 0 ? ~used.get(line) : used.get(line);
  })));
const lines = [...used.keys()].map((line) => world.arcs[line].flat());

const { scale: [sx, sy], translate: [tx, ty] } = world.transform;
const points = (arcs) => arcs.flatMap((arc) => {
  let [x, y] = [0, 0];
  const line = world.arcs[arc < 0 ? ~arc : arc].map(([dx, dy]) => [(x += dx) * sx + tx, (y += dy) * sy + ty]);
  return arc < 0 ? line.reverse() : line;
});
/** Area and center of gravity. */
function middle(ring) {
  let [area, x, y] = [0, 0, 0];
  ring.forEach(([x1, y1], i) => {
    const [x2, y2] = ring[(i + 1) % ring.length];
    const cross = x1 * y2 - x2 * y1;
    [area, x, y] = [area + cross / 2, x + (x1 + x2) * cross, y + (y1 + y2) * cross];
  });
  return { area: Math.abs(area), x: x / (6 * area), y: y / (6 * area) };
}
/** How far the area reaches to both sides at this height. */
function room(ring, x, y) {
  const crossings = ring.flatMap(([x1, y1], i) => {
    const [x2, y2] = ring[(i + 1) % ring.length];
    return y1 > y !== y2 > y ? [x1 + ((y - y1) / (y2 - y1)) * (x2 - x1)] : [];
  });
  return Math.min(...crossings.filter((at) => at > x), 180) - Math.max(...crossings.filter((at) => at < x), -180);
}
const names = world.objects.countries.geometries.flatMap(({ id, type, arcs }) => {
  const code = id && id !== ANTARCTICA && numericToAlpha2(id);
  if (!code) return [];
  const rings = (type === 'Polygon' ? [arcs] : arcs).map(([outer]) => points(outer));
  const [ring, { x, y }] = rings.map((ring) => [ring, middle(ring)]).sort(([, a], [, b]) => b.area - a.area)[0];
  const width = room(ring, x, y);
  return width > 0 && width < 180 ? [[code, x, y, width].map((value) => (typeof value === 'number' ? Math.round(value * 100) / 100 : value))] : [];
});

const file = new URL('../src/assets/world.json', import.meta.url);
mkdirSync(new URL('.', file), { recursive: true });
const text = JSON.stringify({ ...world.transform, lines, countries: rings, names });
writeFileSync(file, text);
console.log(`${lines.length} lines, ${rings.length} areas, ${Math.round(text.length / 1000)} KB`);
