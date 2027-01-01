<script lang="ts">
  import { getCurrentWindow } from '@tauri-apps/api/window';
  import Chart from './Chart.svelte';
  import { mini } from './core';
  import { LOST } from './measurement.svelte';
  import { latest } from './stations';
  import { condition, statementOf } from './status';
  import { desk } from './tabs.svelte';
  import { percent, t } from './text.svelte';

  const win = getCurrentWindow();

  // A target from the command line may arrive meanwhile.
  let rows = desk.lanes.length;
  $effect(() => {
    if (desk.lanes.length !== rows) void mini((rows = desk.lanes.length));
  });

  /** Everywhere except on the buttons: dragging moves the window, a double click brings the full one back. */
  function onmousedown(event: MouseEvent) {
    if (event.button !== 0 || (event.target as Element).closest('button')) return;
    if (event.detail === 2) void desk.resize(false);
    else void win.startDragging();
  }

  /** Whole milliseconds are easier to take in at a glance. */
  const short = (value: number) => (value < 1 ? '<1' : String(Math.round(value)));
</script>

<!-- svelte-ignore a11y_no_static_element_interactions -->
<div class="mini" {onmousedown}>
  {#each desk.lanes as { key, measurement } (key)}
    {const statement = $derived(statementOf(measurement))}
    {const target = $derived(measurement.view?.rows.at(-1))}
    {const ping = $derived(latest(measurement, 0))}
    <div class="row">
      <span class={['dot', condition(measurement)]}></span>
      <div class="who" title="{statement.title}. {statement.text}">
        <b>{measurement.host}</b>
        <span class="small-text">{measurement.running || measurement.problem ? statement.title : t.stopped}</span>
      </div>
      <div class="chart"><Chart {measurement} row={0} size="mini" /></div>
      <div class="value">
        {#if ping === LOST}<b class="hit">{t.lost}</b>{:else}<b>{ping === null ? '–' : short(ping)}</b>{#if ping !== null}&nbsp;ms{/if}{/if}
        <span class={['small-text', { hit: measurement.view?.stations.at(-1)?.mark === 'hit' }]}>{target?.sent ? t.loss(percent(target.loss)) : ''}</span>
      </div>
    </div>
  {/each}
  <div class="tools">
    <button aria-label={t.expand} title="{t.expand} ({t.ctrl}+M)" onclick={() => desk.resize(false)}><span class="icon">&#xE740;</span></button>
    <button class="close" aria-label={t.close} title={t.close} onclick={() => win.close()}><span class="icon">&#xE8BB;</span></button>
  </div>
</div>

<style>
  /* `window.rs` relies on the height of the rows and on this padding. */
  .mini {
    position: relative;
    flex: 1;
    padding: 4px 34px 4px 0;
    overflow: hidden auto;
  }

  .row {
    display: grid;
    grid-template-columns: 8px minmax(0, 1fr) 84px 76px;
    align-items: center;
    gap: 10px;
    height: 52px;
    padding-left: 14px;
    font-variant-numeric: tabular-nums;
  }

  .row + .row {
    box-shadow: 0 -1px var(--divider);
  }

  .who {
    line-height: 18px;
  }

  .who b,
  .who span {
    display: block;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .who b {
    font-weight: 600;
  }

  .chart {
    height: 30px;
  }

  .value {
    line-height: 20px;
    text-align: right;
    white-space: nowrap;
  }

  .value b {
    font-size: 18px;
    font-weight: 600;
  }

  .value span {
    display: block;
  }

  .value .hit {
    color: var(--bad);
  }

  .value b.hit {
    font-size: var(--font-size);
  }

  .tools {
    position: absolute;
    top: 4px;
    right: 4px;
    display: grid;
  }

  .tools button {
    display: grid;
    place-items: center;
    width: 26px;
    height: 26px;
    border-radius: var(--radius-control);
    color: var(--text-secondary);
  }

  .tools button:hover {
    background: var(--subtle);
    color: var(--text);
  }

  .tools .close:hover {
    background: var(--close-hover);
    color: #fff;
  }

  .tools .icon {
    font-size: 11px;
  }

  .tools button:focus-visible {
    outline-offset: -2px;
  }

  @media (width < 350px) {
    .row {
      grid-template-columns: 8px minmax(0, 1fr) 48px 76px;
    }
  }
</style>
