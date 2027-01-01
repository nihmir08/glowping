<script lang="ts">
  import type { Measurement } from './measurement.svelte';
  import Menu, { type Item } from './Menu.svelte';
  import { desk } from './tabs.svelte';
  import { t } from './text.svelte';
  import { tools } from './tools.svelte';

  /** What can be done with a single target needs its measurement. */
  let { measurement }: { measurement?: Measurement } = $props();

  const items = $derived<(Item | null)[]>([
    ...(measurement?.info ? [{ icon: '\uE774', text: t.outside, act: () => void (tools.outside = measurement) }] : []),
    { icon: '\uE968', text: t.ports, act: () => void (tools.ports = { host: measurement?.host ?? '', v6: !!measurement?.info?.v6 }) },
    { icon: '\uEC4A', text: t.loadTest, act: () => void (tools.load = { measurement: measurement ?? null }) },
    null,
    { icon: '\uE81C', text: t.history, keys: `${t.ctrl}+H`, act: () => desk.showHistory() },
    { icon: '\uE713', text: t.settings, keys: `${t.ctrl}+,`, act: () => desk.showSettings() },
  ]);
</script>

<Menu label={t.more} icon={'\uE712'} {items} compact />
