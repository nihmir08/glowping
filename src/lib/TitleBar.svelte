<script lang="ts">
  import { listen } from '@tauri-apps/api/event';
  import { getCurrentWindow } from '@tauri-apps/api/window';
  import { onMount } from 'svelte';
  import { boot, type WindowButton } from './core';
  import { condition } from './status';
  import { desk, type Tab } from './tabs.svelte';
  import { t } from './text.svelte';
  import { updates } from './updates.svelte';

  const win = getCurrentWindow();
  let maximized = $state(false);
  let focused = $state(true);
  /** Hovering over the maximize button is reported by the core (see `snap.rs`). */
  let maximizeState = $state('');

  onMount(() => {
    const sync = () => void win.isMaximized().then((value) => (maximized = value));
    sync();
    const stops = [win.onResized(sync), win.onFocusChanged((event) => (focused = event.payload)), listen<string>('maximize-button', (event) => (maximizeState = event.payload))];
    return () => stops.forEach((stop) => void stop.then((f) => f()));
  });

  /** With a single target there is nothing to switch, and on the board all of them are visible anyway. */
  const several = $derived(desk.tabs.length > 1 && !desk.board);
  const title = (tab: Tab) => (tab.page === 'measure' && tab.measurement.host) || t.untitled;

  function onauxclick(event: MouseEvent, tab: Tab) {
    if (event.button === 1) desk.close(tab);
  }
</script>

{#snippet controls(names: WindowButton[])}
  {#if names.length}
    <div class="controls">
      {#each names as name (name)}
        {#if name === 'minimize'}
          <button aria-label={t.minimize} onclick={() => win.minimize()}>&#xE921;</button>
        {:else if name === 'maximize'}
          <button class={maximizeState} aria-label={maximized ? t.restore : t.maximize} onclick={() => win.toggleMaximize()}>{maximized ? '\uE923' : '\uE922'}</button>
        {:else}
          <button class="close" aria-label={t.close} onclick={() => win.close()}>&#xE8BB;</button>
        {/if}
      {/each}
    </div>
  {/if}
{/snippet}

<header data-tauri-drag-region class={{ inactive: !focused }}>
  {@render controls(boot.buttons.left)}
  {#if desk.canGoBack}
    <button class="back" aria-label={t.back} title={t.back} onclick={() => desk.back()}><span class="icon small">&#xE72B;</span></button>
  {/if}
  <svg class={['logo', !desk.canGoBack && 'first']} width="18" height="18" viewBox="0 0 24 24" aria-hidden="true">
    <path d="M5 19 10 12l5 2 4-9" />
    <circle cx="5" cy="19" r="3" />
    <circle cx="19" cy="5" r="3" />
  </svg>
  {#if several}
    <div class="tabs" role="tablist">
      {#each desk.tabs as tab (tab.key)}
        {const chosen = $derived(!desk.history && tab.key === desk.active.key)}
        <div class={['tab', { chosen }]}>
          <button class="choose" role="tab" aria-selected={chosen} title={title(tab)} onclick={() => desk.select(tab)} onauxclick={(event) => onauxclick(event, tab)}>
            <span class={['dot', condition(tab.measurement)]}></span><span class="title">{title(tab)}</span>
          </button>
          <button class="close-tab" aria-label={t.closeTab} title={t.closeTab} onclick={() => desk.close(tab)}><span class="icon">&#xE8BB;</span></button>
        </div>
      {/each}
    </div>
  {:else}
    <span class="name" data-tauri-drag-region>Glowping</span>
  {/if}
  {#if several || desk.canGoBack}
    <button class="add" aria-label={t.newTab} title="{t.newTab} ({t.ctrl}+T)" onclick={() => desk.add()}><span class="icon small">&#xE710;</span></button>
  {/if}
  {#if updates.newer}
    <button class="newer" title={t.updateTitle(updates.newer.version)} onclick={() => (updates.open = true)}><span class="icon small" aria-hidden="true">&#xE896;</span>{t.updateReady}</button>
  {/if}
  {@render controls(boot.buttons.right)}
</header>

<style>
  header {
    display: flex;
    flex: none;
    align-items: center;
    height: var(--titlebar-height);
    font-size: var(--font-size-small);
  }

  .back,
  .add {
    display: grid;
    flex: none;
    place-items: center;
    height: 36px;
    border-radius: var(--radius-control);
  }

  .back {
    width: 40px;
    margin: 0 6px 0 4px;
  }

  .add {
    width: 32px;
    height: 28px;
    margin: 0 8px 0 6px;
  }

  .back:hover,
  .add:hover {
    background: var(--subtle);
  }

  .back:active,
  .add:active {
    background: var(--subtle-pressed);
    color: var(--text-secondary);
  }

  .logo {
    flex: none;
    margin-right: 10px;
    fill: var(--accent);
    pointer-events: none;
  }

  .logo.first {
    margin-left: 16px;
  }

  .logo path {
    fill: none;
    stroke: var(--accent);
    stroke-width: 2.6;
    stroke-linecap: round;
    stroke-linejoin: round;
  }

  .tabs {
    display: flex;
    flex: 0 1 auto;
    align-self: flex-end;
    min-width: 0;
    height: 36px;
  }

  .tab {
    display: flex;
    align-items: center;
    width: 190px;
    min-width: 64px;
    padding-right: 6px;
    border-radius: 8px 8px 0 0;
  }

  .tab:hover {
    background: var(--subtle);
  }

  .tab.chosen {
    background: var(--card);
    box-shadow: inset 0 0 0 1px var(--divider);
  }

  .choose {
    display: flex;
    flex: 1;
    align-items: center;
    gap: 9px;
    min-width: 0;
    height: 100%;
    padding-left: 12px;
  }

  .title {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .close-tab {
    display: grid;
    flex: none;
    place-items: center;
    width: 26px;
    height: 24px;
    border-radius: var(--radius-control);
  }

  .close-tab:hover {
    background: var(--subtle);
  }

  .close-tab .icon {
    font-size: 9px;
  }

  .newer {
    display: flex;
    flex: none;
    align-items: center;
    gap: 7px;
    height: 24px;
    margin: 0 8px 0 auto;
    padding: 0 10px 1px;
    border-radius: 12px;
    background: var(--accent);
    color: var(--on-accent);
  }

  .newer:hover {
    opacity: 0.9;
  }

  .controls {
    display: flex;
    flex: none;
    align-self: flex-start;
    margin-left: auto;
  }

  .newer + .controls {
    margin-left: 0;
  }

  /* `snap.rs` relies on this size. */
  .controls button {
    width: 46px;
    height: 32px;
    font: 10px/32px var(--font-icons);
    text-align: center;
  }

  .controls button:hover,
  .controls .hover {
    background: var(--subtle);
  }

  .controls button:active,
  .controls .press {
    background: var(--subtle-pressed);
    color: var(--text-secondary);
  }

  .controls .close:hover {
    background: var(--close-hover);
    color: #fff;
  }

  /* Linux desktops have round buttons in the middle of the bar. */
  :global([data-system='linux']) .controls {
    align-self: center;
    gap: 6px;
    padding: 0 10px;
  }

  :global([data-system='linux']) .controls button {
    width: 28px;
    height: 28px;
    border-radius: 50%;
    background: var(--subtle);
    line-height: 28px;
  }

  :global([data-system='linux']) .controls button:hover {
    background: var(--divider);
    color: inherit;
  }

  button:focus-visible {
    outline-offset: -2px;
  }

  .inactive .name,
  .inactive .controls {
    color: var(--text-tertiary);
  }
</style>
