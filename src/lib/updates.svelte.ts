import { installUpdate, lookForUpdate, type Download, type Newer } from './core';
import { kept } from './kept.svelte';

const HOUR = 3_600_000;

/** Newer versions of Glowping. Nothing is installed without being asked for. */
class Updates {
  newer = $state.raw<Newer | null>(null);
  /** The dialog is open. */
  open = $state(false);
  looking = $state(false);
  /** While downloading and installing. */
  download = $state.raw<Download | null>(null);
  /** Key of `updateTroubles`. */
  problem = $state<string | null>(null);

  /** Returns whether there is one. Throws if that could not be found out. */
  async look() {
    this.looking = true;
    try {
      this.newer = await lookForUpdate();
      return !!this.newer;
    } finally {
      this.looking = false;
    }
  }

  /** At the start and every hour. Nobody hears about it if that does not work. */
  follow() {
    const look = () => {
      if (kept.care.updates && !this.newer && !this.download) void this.look().catch(() => {});
    };
    look();
    const timer = setInterval(look, HOUR);
    return () => clearInterval(timer);
  }

  async install() {
    this.problem = null;
    this.download = { done: 0, total: null };
    try {
      await installUpdate((download) => (this.download = download));
    } catch (error) {
      this.problem = String(error);
      this.download = null;
    }
  }
}

export const updates = new Updates();
