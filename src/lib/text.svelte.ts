import { boot, type Texts } from './core';

/** Texts with gaps are called with what belongs into them, in this order. `n` also chooses between singular and plural. */
const GAPS = {
  percent: ['value'],
  loss: ['percent'],
  comparisonWhy: ['name'],
  mapFrom: ['city'],
  mapWorldwide: ['host', 'network'],
  mapStations: ['numbers', 'n'],
  mapTotal: ['distance'],
  mapSource: ['month'],
  mapUnknown: ['n'],
  mapDataWhy: ['month', 'size'],
  mostly: ['from', 'to'],
  targets: ['n'],
  allFine: ['n'],
  affected: ['hosts'],
  version: ['version'],
  outsideWhy: ['target'],
  minutes: ['time'],
  secondsAgo: ['s'],
  minutesAgo: ['m', 's'],
  wholeMinutesAgo: ['m'],
  switchTo: ['v'],
  updateTitle: ['version'],
  updateText: ['current'],
  durationSeconds: ['n'],
  durationMinutes: ['n'],
  durationHours: ['h', 'm']
} as const;

type Ui = Texts['ui'];
type Gaps = typeof GAPS;
type Values<Names extends readonly string[]> = { [I in keyof Names]: string | number };
/** Looked up with keys that come from the core. */
type Open = 'discordTroubles' | 'updateTroubles' | 'outsideTroubles' | 'loadTroubles' | 'mapTroubles' | 'services';
type Spoken = {
  readonly [K in keyof Ui]: K extends keyof Gaps ? (...values: Values<Gaps[K]>) => string : K extends Open ? Record<string, string> : Ui[K];
};

let texts = $state.raw(boot.texts);
const plural = $derived(new Intl.PluralRules(texts.code));
const decimals = $derived(new Intl.NumberFormat(texts.code, { minimumFractionDigits: 1, maximumFractionDigits: 1 }));

function fill(text: string | Partial<Record<Intl.LDMLPluralRule, string>>, names: readonly string[], values: (string | number)[]) {
  const all = Object.fromEntries(names.map((name, i) => [name, values[i]]));
  const chosen = typeof text === 'string' ? text : (text[plural.select(Number(all.n))] ?? text.other ?? '');
  return chosen.replace(/\{(\w+)\}/g, (gap, name) => String(all[name] ?? gap));
}

/** The texts in the current language. Whoever shows one is redrawn when the language changes. */
export const t = new Proxy({} as Spoken, {
  get(_, key) {
    const text = texts.ui[key as keyof Ui] as string;
    const names = GAPS[key as keyof Gaps];
    return names ? (...values: (string | number)[]) => fill(text, names, values) : text;
  },
});

export function setTexts(next: Texts) {
  texts = next;
  document.documentElement.lang = next.code;
}

const decimal = (value: number) => decimals.format(value);

export const ms = (value: number | null) => (value === null ? '–' : decimal(value));

/** Small losses keep a decimal, so that one lost packet among a thousand stays visible. */
export function percent(value: number) {
  return t.percent(value === 0 ? 0 : value < 10 ? decimal(Math.max(value, 0.1)) : Math.round(value));
}

export function clock(seconds: number) {
  const pad = (n: number) => String(n).padStart(2, '0');
  const [h, m, s] = [Math.floor(seconds / 3600), Math.floor(seconds / 60) % 60, Math.floor(seconds) % 60];
  return h ? `${h}:${pad(m)}:${pad(s)}` : `${m}:${pad(s)}`;
}

/** `short` leaves out zero seconds, as on an axis. */
export function ago(seconds: number, short = false) {
  if (short && seconds && seconds % 60 === 0) return t.wholeMinutesAgo(seconds / 60);
  if (!seconds) return t.now;
  return seconds < 60 ? t.secondsAgo(seconds) : t.minutesAgo(Math.floor(seconds / 60), seconds % 60);
}

/** "Germany" for "DE". */
export const country = (code: string) => (code ? (new Intl.DisplayNames([texts.code], { type: 'region' }).of(code) ?? code) : '');

/** "Today", "Monday" or "12 March". */
export function day(at: number) {
  const then = new Date(at);
  const midnight = new Date().setHours(0, 0, 0, 0);
  const days = Math.round((midnight - new Date(at).setHours(0, 0, 0, 0)) / 86_400_000);
  if (days === 0) return t.today;
  if (days === 1) return t.yesterday;
  return then.toLocaleDateString(texts.code, days < 7 ? { weekday: 'long' } : { day: 'numeric', month: 'long' });
}

/** "1.250 km", without pretending to be exact. */
export const kilometers = (value: number) => `${new Intl.NumberFormat(texts.code).format(value < 100 ? Math.round(value) : Math.round(value / 10) * 10)} km`;

/** "January 2027" */
export const month = (at: number) => new Date(at).toLocaleDateString(texts.code, { month: 'long', year: 'numeric' });

export const time = (at: number) => new Date(at).toLocaleTimeString(texts.code, { hour: '2-digit', minute: '2-digit', hour12: false });

export function duration(seconds: number) {
  if (seconds < 60) return t.durationSeconds(Math.round(seconds));
  const minutes = Math.round(seconds / 60);
  return minutes < 60 ? t.durationMinutes(minutes) : t.durationHours(Math.floor(minutes / 60), minutes % 60);
}
