import type { Measurement } from './measurement.svelte';
import { updates } from './updates.svelte';

/** Which dialog is open. */
class Tools {
  ports = $state.raw<{ host: string; v6: boolean } | null>(null);
  outside = $state.raw<Measurement | null>(null);
  load = $state.raw<{ measurement: Measurement | null } | null>(null);

  get open() {
    return !!(this.ports || this.outside || this.load || updates.open);
  }
}

export const tools = new Tools();
