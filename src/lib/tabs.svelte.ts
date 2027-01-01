import { tick } from 'svelte';
import { boot, mini, prefer, ready, recent, type Started, type View, type Wish } from './core';
import { Measurement } from './measurement.svelte';

export class Tab {
  static #next = 0;
  readonly key = Tab.#next++;
  readonly measurement = new Measurement();
  page = $state<'start' | 'measure'>('start');

  static taking(info: Started) {
    const tab = new Tab();
    tab.page = 'measure';
    void tab.measurement.adopt(info);
    return tab;
  }
}

const frame = () => new Promise(requestAnimationFrame);

/** Which targets are open, and what is in front: a tab, all of them, the history or the settings. */
class Desk {
  // What went on without a window is there again.
  tabs = $state<Tab[]>(boot.running.length ? boot.running.map(Tab.taking) : [new Tab()]);
  #active = $state(0);
  /** `null` while a tab is in front; otherwise the history, with or without a chosen measurement. */
  history = $state<{ id: number | null } | null>(null);
  settings = $state(false);
  recent = $state.raw(boot.recent);
  /** What the user has chosen; kept for the next start. */
  #view = $state<View>(boot.view);
  /** How a single target is shown. */
  detail = $state<Exclude<View, 'board'>>(boot.view === 'board' ? 'table' : boot.view);
  /** One target of the board was opened. Going back leads to the board again. */
  #zoomed = $state(false);
  /** The window is small and stays on top. */
  mini = $state(false);

  /** Something other than measurements is in front. */
  readonly #aside = $derived(this.settings || !!this.history);
  readonly active = $derived(this.tabs.find((tab) => tab.key === this.#active) ?? this.tabs[0]);
  /** Everything that has a target. */
  readonly lanes = $derived(this.tabs.filter((tab) => tab.page === 'measure'));
  /** All targets are in front. */
  readonly board = $derived(this.#view === 'board' && !this.#zoomed && this.lanes.length > 0 && !this.#aside);
  /** What is in front, for the menu. */
  readonly view = $derived<View>(this.board ? 'board' : this.detail);

  show(view: View) {
    this.#view = view;
    this.#zoomed = false;
    if (view !== 'board') this.detail = view;
    void prefer(view);
  }

  /** Opens one target of the board. */
  zoom(tab: Tab) {
    this.#zoomed = true;
    this.select(tab);
  }

  showHistory(id: number | null = null) {
    this.settings = false;
    this.history = { id };
  }

  showSettings() {
    this.history = null;
    this.settings = true;
  }

  select(tab: Tab) {
    this.history = null;
    this.settings = false;
    this.#active = tab.key;
  }

  add() {
    // One empty tab is enough.
    const tab = this.tabs.find((tab) => tab.page === 'start') ?? new Tab();
    if (!this.tabs.some(({ key }) => key === tab.key)) this.tabs.push(tab);
    this.select(this.tabs.find(({ key }) => key === tab.key)!);
    void this.refresh();
  }

  /** From the command line, or from a click on a message. */
  follow({ open, focus }: Wish) {
    if (open) this.open(open.host, open.v6);
    const tab = focus === null ? undefined : this.tabs.find(({ measurement }) => measurement.info?.id === focus);
    if (tab) this.zoom(tab);
    if (this.mini && tab) void this.resize(false);
  }

  /** Measures a target: in the current tab if that is still empty, otherwise in a new one. */
  open(host: string, v6 = false) {
    if (this.#aside || this.active.page === 'measure') this.add();
    const tab = this.active;
    tab.page = 'measure';
    void tab.measurement.start(host, v6);
  }

  close(tab: Tab) {
    tab.measurement.close();
    if (this.tabs.length === 1) {
      tab.page = 'start';
      this.#zoomed = false;
      return void this.refresh();
    }
    const at = this.tabs.findIndex(({ key }) => key === tab.key);
    const active = this.active.key === tab.key;
    this.tabs.splice(at, 1);
    if (active) this.#active = this.tabs[Math.min(at, this.tabs.length - 1)].key;
    if (!this.lanes.length) this.#zoomed = false;
  }

  step(by: number) {
    const at = this.tabs.findIndex(({ key }) => key === this.active.key);
    this.select(this.tabs.at((at + by) % this.tabs.length)!);
  }

  get canGoBack() {
    return !this.board && (this.#aside || this.active.page === 'measure' || (this.#zoomed && this.lanes.length > 0));
  }

  back() {
    if (!this.canGoBack) return;
    if (this.settings) {
      this.settings = false;
    } else if (this.history) {
      this.history = this.history.id === null ? null : { id: null };
    } else if (this.#zoomed) {
      this.#zoomed = false;
    } else {
      this.active.measurement.close();
      this.active.page = 'start';
    }
    void this.refresh();
  }

  async refresh() {
    this.recent = await recent();
  }

  /** Switches between the full window and the small one. The core hides it until the new picture is drawn. */
  async resize(small: boolean) {
    if (small === this.mini || (small && !this.lanes.length)) return;
    await mini(small ? this.lanes.length : null);
    this.mini = small;
    await tick();
    await frame();
    await frame();
    void ready();
  }
}

export const desk = new Desk();
