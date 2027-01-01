import { Channel, invoke } from '@tauri-apps/api/core';

/** One of the files in `languages`; English has all texts. */
type English = typeof import('../../languages/en.json');
export interface Texts {
  /** As in `de` or `pt-BR`. */
  code: string;
  ui: English['ui'];
}

export interface Language {
  code: string;
  name: string;
}
/** The table, the route drawn as a line, all targets at once, or the route on a map. */
export type View = 'table' | 'route' | 'board' | 'map';

export interface Accent {
  dark: string;
  light: string;
}

export interface Recent {
  host: string;
  at: number;
  average: number | null;
  loss: number;
}

export interface Row {
  nr: number | null;
  target: boolean;
  ip: string | null;
  others: string[];
  sent: number;
  received: number;
  loss: number;
  best: number | null;
  average: number | null;
  worst: number | null;
  last: number | null;
  jitter: number | null;
  /** One value per round from `first` on: milliseconds, -1 for lost, `null` if still open or not asked. */
  samples: (number | null)[];
}

export type Part = 'home' | 'vpn' | 'provider' | 'exchange' | 'transit' | 'target';

/** What is known about the station in a row. */
export interface Station {
  part: Part | null;
  /** `hit`: its loss reaches the target. `harmless`: it only answers rarely. */
  mark: 'hit' | 'harmless' | null;
  network: string | null;
  asn: number | null;
  country: string | null;
}

export interface Table {
  round: number;
  first: number;
  rows: Row[];
  /** One per row. */
  stations: Station[];
  names: Record<string, string>;
}

export interface Statement {
  level: 'wait' | 'good' | 'note' | 'warn' | 'bad';
  title: string;
  text: string;
}

/** A target measured on the side: the same one over the other version of IP, or a well-known server. */
export interface Comparison {
  name: string;
  v6: boolean;
  average: number | null;
  loss: number;
}

export interface Update extends Table {
  statement: Statement;
  other: Comparison | null;
  reference: Comparison | null;
  /** What could help to find out more: servers elsewhere, or a look at single ports. */
  next: 'outside' | 'port' | 'load' | null;
}

export interface Started {
  id: number;
  host: string;
  ip: string;
  v6: boolean;
  both: boolean;
  /** Milliseconds since 1970. */
  began: number;
}

/** One measurement in the history. Times are milliseconds since 1970. */
export interface Entry {
  id: number;
  host: string;
  ip: string;
  began: number;
  ended: number;
  sent: number;
  loss: number;
  average: number | null;
  /** Minutes in which something was wrong. */
  trouble: number;
}

export interface Minute {
  at: number;
  sent: number;
  lost: number;
  average: number | null;
  worst: number | null;
}

export interface Past extends Table {
  entry: Entry;
  statement: Statement;
  minutes: Minute[];
  events: { from: number; to: number; statement: Statement }[];
}

/** What is shared: a measurement in a tab or one from the history. */
export type Source = { live: number } | { past: number };

export interface Open {
  host: string;
  v6: boolean;
}

/** What the window should show: a target from the command line or a measurement that is running already. */
export interface Wish {
  open: Open | null;
  focus: number | null;
}

/** What Glowping does while nobody is looking. */
export interface Care {
  background: boolean;
  notify: boolean;
  /** Address of a webhook, or empty. */
  discord: string;
  /** Look for a newer version at the start and every hour. */
  updates: boolean;
}

/** A version that is newer than this one. */
export interface Newer {
  version: string;
  /** What has changed, as Markdown. */
  notes: string;
}

export interface Download {
  done: number;
  total: number | null;
}

/** One server elsewhere that has asked the target as well. */
export interface Look {
  country: string;
  city: string;
  network: string;
  loss: number | null;
  average: number | null;
}

export interface Door {
  port: number;
  state: 'open' | 'closed' | 'silent';
  time: number | null;
}

export interface Phase {
  ping: number | null;
  loss: number;
  /** Megabits per second. */
  speed: number | null;
}

export type LoadPart = 'idle' | 'down' | 'up';

/** News from a running load test. */
export interface LoadStep {
  part: LoadPart;
  /** Seconds since the beginning and milliseconds, -1 for a lost packet. */
  pings: [number, number][];
  speed: number | null;
}

export type LoadResult = Record<LoadPart, Phase> & { statement: Statement };

/** Where a station is, and how that is known: from its name, from its neighbors, or only from a database. */
export interface Found {
  city: string;
  country: string;
  latitude: number;
  longitude: number;
  source: 'name' | 'neighbor' | 'database';
}

/** The data for the map. */
export interface Atlas {
  /** Milliseconds since 1970; `null` if nothing has been fetched yet. */
  created: number | null;
  /** Megabytes. */
  size: number;
}

export type Mode = 'dark' | 'light';

/** CSS of the theme in use (empty for the look of Windows) and the mode that applies with it. */
export interface Outfit {
  css: string;
  mode: Mode | null;
}

export interface Theme {
  id: string;
  name: string;
  /** From the folder of the user. */
  own: boolean;
  /** The theme only fits this mode. */
  mode: Mode | null;
}

export type WindowButton = 'minimize' | 'maximize' | 'close';

interface Boot extends Wish {
  version: string;
  system: 'windows' | 'linux';
  /** The buttons of the window, in the order and on the side the system wants them. */
  buttons: Record<'left' | 'right', WindowButton[]>;
  /** There is a place for icons next to the clock. */
  icons: boolean;
  mica: boolean;
  accent: Accent | null;
  recent: Recent[];
  texts: Texts;
  /** What is set; `null` follows Windows. */
  language: string | null;
  languages: Language[];
  view: View;
  care: Care;
  /** `null` if this copy cannot offer the command in terminals. */
  terminal: boolean | null;
  look: Outfit;
  theme: string;
  mode: Mode | null;
  running: Started[];
}

declare global {
  interface Window {
    __GLOWPING__: Boot;
  }
}

export const boot = window.__GLOWPING__;

export function start(host: string, v6: boolean, onUpdate: (update: Update) => void) {
  const updates = new Channel<Update>();
  updates.onmessage = onUpdate;
  return invoke<Started>('start', { host, v6, updates });
}

/** A new window takes over a measurement that went on without one. */
export function attach(id: number, onUpdate: (update: Update) => void) {
  const updates = new Channel<Update>();
  updates.onmessage = onUpdate;
  return invoke<boolean>('attach', { id, updates });
}

export function outside(id: number, onProgress: (looks: Look[]) => void) {
  const progress = new Channel<Look[]>();
  progress.onmessage = onProgress;
  return invoke<Statement>('outside', { id, progress });
}

export function load(id: number | null, onStep: (step: LoadStep) => void) {
  const progress = new Channel<LoadStep>();
  progress.onmessage = onStep;
  return invoke<LoadResult>('load', { id, progress });
}

export const themes = () => invoke<Theme[]>('themes');
export const wear = (theme: string, mode: Mode | null) => invoke<void>('wear', { theme, mode });
export const openThemes = () => invoke<void>('open_themes');
export const atlas = () => invoke<Atlas>('atlas');
export const locate = (stations: { ip: string | null; name: string | null; best: number | null }[]) => invoke<(Found | null)[]>('locate', { stations });
export const removeAtlas = () => invoke<void>('remove_atlas');
export const visit = (place: 'places' | 'project' | 'licenses') => invoke<void>('visit', { place });

export function fetchAtlas(onShare: (share: number) => void) {
  const progress = new Channel<number>();
  progress.onmessage = onShare;
  return invoke<void>('fetch_atlas', { progress });
}

export const terminal = (wanted: boolean) => invoke<boolean>('terminal', { wanted });
export const lookForUpdate = () => invoke<Newer | null>('look_for_update');

/** Ends Glowping and starts the new version. Only returns if something went wrong. */
export function installUpdate(onProgress: (download: Download) => void) {
  const progress = new Channel<Download>();
  progress.onmessage = onProgress;
  return invoke<void>('install_update', { progress });
}

export const stopLoad = () => invoke<void>('stop_load');
export const knock = (host: string, v6: boolean, ports: number[]) => invoke<Door[]>('knock', { host, v6, ports });
export const care = (care: Care) => invoke<void>('care', { care });
/** `false` if Windows does not show messages of Glowping. */
export const messagesAllowed = () => invoke<boolean>('messages_allowed');
export const openMessageSettings = () => invoke<void>('open_message_settings');
export const tryDiscord = (webhook: string) => invoke<void>('try_discord', { webhook });
export const stop = (id: number) => invoke<void>('stop', { id });
export const close = (id: number) => invoke<void>('close', { id });
export const recent = () => invoke<Recent[]>('recent');
export const forget = (host: string) => invoke<Recent[]>('forget', { host });
export const report = (source: Source, format: 'text' | 'csv' | 'json' | 'html') => invoke<string | null>('report', { source, format });
export const save = (source: Source) => invoke<boolean>('save', { source });
/** Only under Linux, where the page cannot put pictures into the clipboard. */
export const copyPicture = (png: ArrayBuffer) => invoke<boolean>('copy_picture', png);
export const history = (filter: string, before?: number) => invoke<Entry[]>('history', { filter, before });
export const past = (id: number) => invoke<Past | null>('past', { id });
export const erase = (id?: number) => invoke<void>('erase', { id });
export const speak = (language: string | null) => invoke<Texts>('speak', { language });
export const prefer = (view: View) => invoke<void>('prefer', { view });
/** A small window with room for so many targets; `null` brings the full one back. Hidden until `ready`. */
export const mini = (rows: number | null) => invoke<void>('mini', { rows });
export const ready = () => invoke<void>('ready');
