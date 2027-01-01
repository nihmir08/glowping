import { attach, close, start, stop, type Entry, type Past, type Source, type Started, type Statement, type Table, type Update } from './core';

/** Rounds kept for the charts; the core remembers just as many. */
export const HISTORY = 300;
export const LOST = -1;

/** A table with charts, no matter whether it is still growing or comes from the history. */
export interface Shown {
  host: string;
  ip: string | null;
  view: Table | null;
  statement: Statement | null;
  source: Source | null;
  /** Milliseconds since 1970. */
  began: number;
  seconds: number;
  /** Response times of a row, each at the place `round % HISTORY`; NaN where there is none. */
  samples(key: number): Float32Array | undefined;
}

/** The target keeps its history when the route becomes longer or shorter. */
export const rowKey = (row: { target: boolean; nr: number | null }) => (row.target ? 0 : (row.nr ?? 0));

function collect(samples: Map<number, Float32Array>, table: Table) {
  const present = new Set<number>();
  for (const row of table.rows) {
    const key = rowKey(row);
    present.add(key);
    let values = samples.get(key);
    if (!values) samples.set(key, (values = new Float32Array(HISTORY).fill(NaN)));
    for (let i = 0; i < row.samples.length; i++) values[(table.first + i) % HISTORY] = row.samples[i] ?? NaN;
  }
  // A station that is no longer on the route starts afresh if it ever comes back.
  for (const key of samples.keys()) if (!present.has(key)) samples.delete(key);
}

/** One target, from typing its name to stopping. */
export class Measurement implements Shown {
  host = $state('');
  running = $state(false);
  info = $state.raw<Started | null>(null);
  view = $state.raw<Update | null>(null);
  /** Why it did not even start. */
  problem = $state<'input' | 'name' | null>(null);
  seconds = $state(0);
  /** Looking up the name takes unusually long. */
  looking = $state(false);
  began = 0;

  #samples = new Map<number, Float32Array>();
  #attempt = 0;
  #timer = 0;

  get ip() {
    return this.info?.ip ?? null;
  }

  get statement() {
    return this.view?.statement ?? null;
  }

  get source() {
    return this.info && { live: this.info.id };
  }

  async start(typed: string, v6 = false) {
    this.close();
    const attempt = ++this.#attempt;
    const patience = setTimeout(() => (this.looking = attempt === this.#attempt), 700);
    this.host = typed.trim();
    this.seconds = 0;
    this.running = true;
    try {
      const info = await start(typed, v6, (update) => this.#take(attempt, update));
      // Closed or replaced while the name was still being looked up.
      if (attempt !== this.#attempt) return void close(info.id);
      this.#follow(info);
      // Stopped in the meantime.
      if (!this.running) this.#end();
    } catch (error) {
      if (attempt !== this.#attempt) return;
      this.running = false;
      this.problem = error === 'input' ? 'input' : 'name';
    } finally {
      clearTimeout(patience);
      if (attempt === this.#attempt) this.looking = false;
    }
  }

  /** Takes over a measurement that went on while there was no window. */
  async adopt(info: Started) {
    const attempt = ++this.#attempt;
    this.running = true;
    this.#follow(info);
    if (!(await attach(info.id, (update) => this.#take(attempt, update))) && attempt === this.#attempt) this.stop();
  }

  #take(attempt: number, update: Update) {
    if (attempt !== this.#attempt) return;
    collect(this.#samples, update);
    this.view = update;
  }

  #follow(info: Started) {
    this.info = info;
    this.host = info.host;
    this.began = info.began;
    const count = () => (this.seconds = Math.max(0, Math.floor((Date.now() - info.began) / 1000)));
    count();
    this.#timer = window.setInterval(count, 1000);
  }

  /** The table stays as it is and can still be shared. */
  stop() {
    this.running = false;
    this.#end();
  }

  /** Forgets everything. */
  close() {
    this.#attempt++;
    clearInterval(this.#timer);
    if (this.info) void close(this.info.id);
    this.running = false;
    this.info = null;
    this.view = null;
    this.problem = null;
    this.looking = false;
    this.#samples.clear();
  }

  #end() {
    clearInterval(this.#timer);
    if (this.info) void stop(this.info.id);
  }

  samples(key: number) {
    return this.#samples.get(key);
  }
}

/** A measurement from the history. */
export class PastMeasurement implements Shown {
  entry: Entry;
  view: Past;
  #samples = new Map<number, Float32Array>();

  constructor(past: Past) {
    this.entry = past.entry;
    this.view = past;
    collect(this.#samples, past);
  }

  get host() {
    return this.entry.host;
  }

  get ip() {
    return this.entry.ip;
  }

  get statement() {
    return this.view.statement;
  }

  get source() {
    return { past: this.entry.id };
  }

  get began() {
    return this.entry.began;
  }

  get seconds() {
    return Math.round((this.entry.ended - this.entry.began) / 1000);
  }

  samples(key: number) {
    return this.#samples.get(key);
  }
}
