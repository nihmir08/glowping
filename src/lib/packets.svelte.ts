import { onDestroy } from 'svelte';
import { HISTORY, LOST, type Measurement } from './measurement.svelte';

/** Calls `travel` once for every packet to the target as soon as it is clear whether it arrived. */
export function followPackets(from: () => Measurement, travel: (lost: boolean) => void) {
  let seen: Set<number> | null = null;
  let host = '';
  $effect(() => {
    const measurement = from();
    const round = measurement.view?.round ?? 0;
    const samples = measurement.samples(0);
    if (!samples) return;
    if (host !== measurement.host) [seen, host] = [null, measurement.host];
    const fresh: number[] = [];
    for (let n = Math.max(1, round - 5); n <= round; n++) if (!Number.isNaN(samples[n % HISTORY]) && !seen?.has(n)) fresh.push(n);
    // What was there before somebody looked does not travel any more.
    const first = !seen;
    seen = new Set([...(seen ?? [])].filter((n) => n > round - 8 && n <= round).concat(fresh));
    if (!first && measurement.running) for (const n of fresh) travel(samples[n % HISTORY] === LOST);
  });
}

/** Where an element is at a moment, as CSS. The transform always has to consist of the same functions. */
export interface Place {
  transform: string;
  opacity: number;
}

/** Milliseconds between two places that are worked out. Everything in between is up to the browser. */
const STEP = 16;

/**
 * Moves elements for a while. A new start replaces the one before. The way is handed to the browser as a whole, which
 * then shows it as smoothly as the screen can, without the page having to work for every single picture.
 */
export class Journey {
  #running = new Map<HTMLElement, { animation: Animation; frames: () => Keyframe[] }>();
  #calm = matchMedia('(prefers-reduced-motion: reduce)');

  constructor() {
    onDestroy(() => this.#running.forEach(({ animation }) => animation.cancel()));
  }

  /** `place` gets the share of the time that has passed, 0 to 1. */
  start(element: HTMLElement, duration: number, place: (share: number) => Place) {
    if (this.#calm.matches || document.hidden) return;
    const count = Math.ceil(duration / STEP);
    const frames = () => Array.from({ length: count + 1 }, (_, n) => ({ ...place(n / count) }));
    this.#running.get(element)?.animation.cancel();
    const animation = element.animate(frames(), duration);
    const entry = { animation, frames };
    this.#running.set(element, entry);
    animation.onfinish = () => this.#running.get(element) === entry && this.#running.delete(element);
  }

  /** The way has changed while something is traveling along it. */
  refresh() {
    for (const { animation, frames } of this.#running.values()) (animation.effect as KeyframeEffect).setKeyframes(frames());
  }
}
