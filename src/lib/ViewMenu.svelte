<script lang="ts">
  import type { View } from './core';
  import Menu, { type Item } from './Menu.svelte';
  import { desk } from './tabs.svelte';
  import { t } from './text.svelte';

  const VIEWS: View[] = ['table', 'route', 'board'];
  const items = $derived<(Item | null)[]>([
    ...VIEWS.map((view, i) => ({ text: t.views[view], keys: `${t.ctrl}+${i + 1}`, checked: desk.view === view, act: () => desk.show(view) })),
    null,
    { text: t.views.map, keys: `${t.ctrl}+4`, checked: desk.view === 'map', act: () => desk.show('map') },
    null,
    { icon: '\uE8A7', text: t.mini, keys: `${t.ctrl}+M`, act: () => void desk.resize(true) },
  ]);
</script>

<Menu label={t.view} icon={'\uE8A9'} {items} />
