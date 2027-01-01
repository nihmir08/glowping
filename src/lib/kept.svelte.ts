import { boot, type Care, type Mode, type Theme } from './core';

/** What is set, as the core has saved it. */
class Kept {
  care = $state.raw<Care>(boot.care);
  /** Whether the command works in terminals; `null` if this copy cannot offer it. */
  terminal = $state(boot.terminal);
  /** `null` follows Windows. */
  language = $state<string | null>(boot.language);
  /** Empty for the look of Windows. */
  theme = $state(boot.theme);
  /** All there are, as soon as the settings were open once. */
  themes = $state.raw<Theme[]>([]);
  /** `null` follows Windows. */
  mode = $state<Mode | null>(boot.mode);
}

export const kept = new Kept();
