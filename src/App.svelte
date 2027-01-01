<script lang="ts">
  import { listen } from '@tauri-apps/api/event';
  import { getCurrentWindow } from '@tauri-apps/api/window';
  import { onMount } from 'svelte';
  import { boot, type Wish } from './lib/core';
  import Board from './lib/Board.svelte';
  import HistoryPage from './lib/HistoryPage.svelte';
  import LoadDialog from './lib/LoadDialog.svelte';
  import Measure from './lib/Measure.svelte';
  import Mini from './lib/Mini.svelte';
  import Notice from './lib/Notice.svelte';
  import OutsideDialog from './lib/OutsideDialog.svelte';
  import PastPage from './lib/PastPage.svelte';
  import PortDialog from './lib/PortDialog.svelte';
  import SettingsPage from './lib/SettingsPage.svelte';
  import Start from './lib/Start.svelte';
  import { desk } from './lib/tabs.svelte';
  import { t } from './lib/text.svelte';
  import TitleBar from './lib/TitleBar.svelte';
  import { tools } from './lib/tools.svelte';
  import Tooltip from './lib/Tooltip.svelte';
  import UpdateDialog from './lib/UpdateDialog.svelte';
  import { updates } from './lib/updates.svelte';

  // The taskbar shows what is being measured.
  $effect(() => {
    const { active, lanes } = desk;
    const all = (desk.board || desk.mini) && lanes.length > 1;
    const shown = all ? t.targets(lanes.length) : (desk.mini || desk.board ? lanes[0] : active).measurement.host;
    void getCurrentWindow().setTitle(shown ? `${shown} – Glowping` : 'Glowping');
  });

  onMount(() => {
    desk.follow(boot);
    // Started once more, or a message was clicked.
    const stop = listen<Wish>('wish', ({ payload }) => desk.follow(payload));
    return () => void stop.then((f) => f());
  });

  onMount(() => updates.follow());

  function onkeydown(event: KeyboardEvent) {
    // A dialog is in front.
    if (tools.open) return;
    const { measurement, page } = desk.active;
    const key = event.key.toLowerCase();
    if (desk.mini) {
      if (key === 'escape' || (event.ctrlKey && key === 'm')) void desk.resize(false);
      return;
    }
    if (event.ctrlKey && !event.altKey) {
      const view = (['table', 'route', 'board', 'map'] as const)[Number(key) - 1];
      if (view && desk.lanes.length && !desk.history && !desk.settings) desk.show(view);
      else if (key === 'm') void desk.resize(true);
      // On the board no tab is in front.
      else if (desk.board && 'tw'.includes(key)) return;
      else if (desk.board && key === 'tab') return;
      else if (key === 't') desk.add();
      else if (key === 'w') desk.close(desk.active);
      else if (key === 'h') desk.showHistory();
      else if (key === ',') desk.showSettings();
      else if (key === 'tab') desk.step(event.shiftKey ? -1 : 1);
      else return;
      event.preventDefault();
    } else if (event.key === 'F5' && page === 'measure' && !desk.history && !desk.settings && !desk.board) {
      void measurement.start(measurement.host, measurement.info?.v6);
    } else if (event.key === 'ArrowLeft' && event.altKey) {
      desk.back();
    }
  }
</script>

<svelte:window {onkeydown} onmouseup={(event) => event.button === 3 && !desk.mini && desk.back()} />

{#if desk.mini}
  <Mini />
{:else}
  <TitleBar />
  <main>
    {#if desk.settings}
      <SettingsPage />
    {:else if desk.history?.id != null}
      {#key desk.history.id}<PastPage id={desk.history.id} />{/key}
    {:else if desk.history}
      <HistoryPage />
    {:else if desk.board}
      <Board />
    {:else}
      {#key desk.active.key}
        {#if desk.active.page === 'start'}
          <Start />
        {:else}
          <Measure measurement={desk.active.measurement} />
        {/if}
      {/key}
    {/if}
  </main>
  <Tooltip />
  {#if tools.ports}<PortDialog target={tools.ports} />{/if}
  {#if tools.outside}<OutsideDialog measurement={tools.outside} />{/if}
  {#if tools.load}<LoadDialog measurement={tools.load.measurement} />{/if}
  {#if updates.open}<UpdateDialog />{/if}
  <Notice />
{/if}

<style>
  main {
    display: flex;
    flex: 1;
    flex-direction: column;
    min-height: 0;
  }
</style>
