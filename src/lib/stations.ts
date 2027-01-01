import type { Row, Station } from './core';
import { HISTORY, LOST, rowKey, type Shown } from './measurement.svelte';
import { t } from './text.svelte';

/** So many lost packets in a row mean "gone", as in the core. */
const GONE = 4;

/** Silent stations have no numbers worth showing; at the target silence is the result. */
export const known = (row: Row) => row.received > 0 || row.target;

/** At home and at the end of a tunnel the name of the device, elsewhere the network. */
export function stationName(shown: Shown, row: Row, station: Station) {
  if (row.target) return shown.host;
  if (!row.ip) return t.silent;
  const own = shown.view?.names[row.ip];
  if (station.part === 'vpn') return own ?? t.parts.vpn;
  return station.part === 'home' ? (own ?? (row.nr === 1 ? t.router : row.ip)) : (station.network ?? own ?? row.ip);
}

/** Results of a row from the newest to the oldest: milliseconds or `LOST`. Packets still on their way are left out. */
export function* results(shown: Shown, key: number, most = HISTORY) {
  const samples = shown.samples(key);
  const round = shown.view?.round ?? 0;
  for (let back = 0; samples && back < Math.min(round, most); back++) {
    const value = samples[(round - back) % HISTORY];
    if (!Number.isNaN(value)) yield value;
  }
}

/** The latest result of a row, or `null` if there is none yet. */
export const latest = (shown: Shown, key: number): number | null => results(shown, key, 10).next().value ?? null;

/** Answered before, but not any more. */
export function gone(shown: Shown, key: number) {
  let lost = 0;
  for (const value of results(shown, key, 12)) {
    if (value !== LOST) break;
    lost++;
  }
  return lost >= GONE;
}

/** The first row behind which packets are missing at the target, or `Infinity`. */
export function brokenFrom(shown: Shown) {
  const { view } = shown;
  if (!view) return Infinity;
  const hit = view.stations.findIndex(({ mark }) => mark === 'hit');
  const target = view.rows.at(-1);
  if (hit >= 0 || !target?.received || !gone(shown, rowKey(target))) return hit < 0 ? Infinity : hit;
  return view.rows.findLastIndex((row) => row.received > 0 && !gone(shown, rowKey(row))) + 1;
}

/** Networks with servers in many cities, where the closest one answers. Websites with one of them seem to be next door. */
const WORLDWIDE = new Set([
  714, 2635, 2906, 6185, 8075, 13335, 14618, 15169, 16509, 16625, 19551, 20940, 22822, 30148, 32590, 32934, 33438, 36459, 54113, 60068, 199524, 209242, 396982,
]);
/** In milliseconds: further away it is not the closest one that answers. */
const CLOSE_BY = 40;

/** Whether the target only seems to be close, because its network has servers everywhere. */
export const isWorldwide = (row: Row, station: Station) => station.asn !== null && WORLDWIDE.has(station.asn) && row.best !== null && row.best < CLOSE_BY;
