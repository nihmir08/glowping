import type { Row, Station } from './core';
import { HISTORY, LOST, rowKey, type Shown } from './measurement.svelte';
import { clock, day, ms, percent, t, time } from './text.svelte';

const WIDTH = 1120;
const EDGE = 28;
const HEAD = 146;
const LINE = 38;
/** Sharp on every screen. */
const SCALE = 2;
/** Right edges of the number columns and of the chart, from the left. */
const COLUMNS = [430, 512, 606, 670, 738, 836, 904, WIDTH - EDGE - 16];
const TITLES = [2, 3, 4, 5, 6, 7, 8, 10];

/** What everybody may see: nothing from the own home, and not the station that tells where the line is. */
function publicName(row: Row, station: Station, shown: Shown, nearest: boolean): [string, string] {
  if (row.target) return [shown.host, row.ip && row.ip !== shown.host ? row.ip : ''];
  if (!row.ip) return [t.silent, ''];
  if (station.part === 'home') return [t.homeNetwork, ''];
  if (station.part === 'vpn') return [t.parts.vpn, ''];
  const name = station.network ?? shown.view!.names[row.ip] ?? row.ip;
  if (nearest) return [station.network ?? t.parts.provider, ''];
  return [name, name === row.ip ? '' : row.ip];
}

/** The table as a picture for forums and chats. */
export function picture(shown: Shown) {
  const { view, statement } = shown;
  if (!view || !statement) return null;
  const style = getComputedStyle(document.documentElement);
  const color = (name: string) => style.getPropertyValue(name).trim();
  const height = HEAD + LINE * (view.rows.length + 1) + 52;

  const canvas = document.createElement('canvas');
  canvas.width = WIDTH * SCALE;
  canvas.height = height * SCALE;
  const c = canvas.getContext('2d')!;
  c.scale(SCALE, SCALE);
  c.textBaseline = 'middle';
  const font = (size: number, weight = 400) => (c.font = `${weight} ${size}px 'Segoe UI Variable Text', 'Segoe UI', system-ui, sans-serif`);
  const write = (text: string, x: number, y: number, fill: string, align: CanvasTextAlign = 'left') => {
    c.fillStyle = fill;
    c.textAlign = align;
    c.fillText(text, x, y);
    return x + c.measureText(text).width;
  };
  const text = color('--text');
  const soft = color('--text-tertiary');

  c.fillStyle = color('--window-solid');
  c.fillRect(0, 0, WIDTH, height);
  font(24, 600);
  write(shown.host, EDGE, 40, text);
  font(13);
  write(`${day(shown.began)}, ${time(shown.began)}, ${t.minutes(clock(shown.seconds))}`, WIDTH - EDGE, 40, soft, 'right');

  const state = { wait: soft, note: soft, good: color('--good'), warn: color('--warn'), bad: color('--bad') }[statement.level];
  c.fillStyle = color('--card');
  c.beginPath();
  c.roundRect(EDGE, 68, WIDTH - 2 * EDGE, 46, 4);
  c.fill();
  c.fillStyle = state;
  c.beginPath();
  c.arc(EDGE + 20, 91, 5, 0, 7);
  c.fill();
  font(14, 600);
  const after = write(statement.title, EDGE + 38, 91, text);
  font(14);
  let words = statement.text;
  while (words && c.measureText(words).width > WIDTH - EDGE - 16 - after - 12) words = words.replace(/\s*\S+$/, '');
  if (words !== statement.text) words += '…';
  write(words, after + 12, 91, text);

  c.fillStyle = color('--card');
  c.beginPath();
  c.roundRect(EDGE, HEAD - 16, WIDTH - 2 * EDGE, LINE * (view.rows.length + 1) + 12, 4);
  c.fill();
  font(12);
  write(t.columns[0], EDGE + 16, HEAD + 4, soft);
  write(t.columns[1], EDGE + 54, HEAD + 4, soft);
  TITLES.forEach((title, i) => write(t.columns[title], COLUMNS[i], HEAD + 4, soft, 'right'));

  // Behind a tunnel the next station belongs to the VPN and says nothing about the own line.
  const nearest = view.stations[0]?.part === 'vpn' ? -1 : view.stations.findIndex((station, i) => station.part !== 'home' && !!view.rows[i].ip && !view.rows[i].target);
  view.rows.forEach((row, i) => {
    const station = view.stations[i];
    const y = HEAD + LINE * (i + 1);
    const known = row.received > 0 || row.target;
    c.fillStyle = color('--divider');
    c.fillRect(EDGE, y - LINE / 2, WIDTH - 2 * EDGE, 1);
    font(14);
    if (row.nr) write(String(row.nr), EDGE + 16, y, soft);
    const [name, address] = publicName(row, station, shown, i === nearest);
    font(14, row.target ? 600 : 400);
    const end = write(name, EDGE + 54, y, known ? text : soft);
    font(12);
    if (address && end + 10 + c.measureText(address).width < COLUMNS[0] - 60) write(address, end + 10, y, soft);
    if (!known) return;
    const hit = station.mark === 'hit';
    font(14, hit ? 600 : 400);
    write(percent(row.loss), COLUMNS[0], y, hit ? color('--bad') : text, 'right');
    font(14);
    [String(row.sent), String(row.received), ms(row.best), ms(row.average), ms(row.worst), ms(row.last)].forEach((value, n) => write(value, COLUMNS[n + 1], y, text, 'right'));
    line(c, shown, rowKey(row), COLUMNS[7] - 130, y - 12, color('--chart-line'), color('--chart-loss'));
  });
  font(12);
  write('Glowping', WIDTH - EDGE, height - 22, soft, 'right');
  return canvas;
}

function line(c: CanvasRenderingContext2D, shown: Shown, key: number, left: number, top: number, stroke: string, loss: string) {
  const values = shown.samples(key);
  const round = shown.view!.round;
  if (!values) return;
  const count = Math.max(30, Math.min(130, round));
  const at = (back: number) => (round - back < 1 ? NaN : values[(round - back) % HISTORY]);
  let highest = 10;
  for (let back = 0; back < count; back++) highest = Math.max(highest, at(back) || 0);
  c.fillStyle = loss;
  c.strokeStyle = stroke;
  c.lineWidth = 1.5;
  c.lineJoin = 'round';
  c.beginPath();
  for (let back = count - 1; back >= 0; back--) {
    const x = left + 130 - (back * 130) / (count - 1);
    const value = at(back);
    if (value === LOST) c.fillRect(x - 0.5, top + 2, 1.5, 20);
    else if (value >= 0) c.lineTo(x, top + 22 - (value / highest) * 19);
  }
  c.stroke();
}
