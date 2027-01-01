<script lang="ts">
  import { onMount } from 'svelte';
  import { erase, past } from './core';
  import InfoBar from './InfoBar.svelte';
  import { PastMeasurement } from './measurement.svelte';
  import Menu from './Menu.svelte';
  import RouteTable from './RouteTable.svelte';
  import { copyText, saveFile, shareItems } from './share';
  import { desk } from './tabs.svelte';
  import { day, duration, t, time } from './text.svelte';
  import TimeChart from './TimeChart.svelte';

  let { id }: { id: number } = $props();

  let shown = $state.raw<PastMeasurement | null>(null);
  onMount(async () => {
    const found = await past(id);
    if (found) shown = new PastMeasurement(found);
    else desk.back();
  });

  async function remove() {
    await erase(id);
    desk.back();
  }

  function onkeydown(event: KeyboardEvent) {
    if (!shown || !event.ctrlKey) return;
    const key = event.key.toLowerCase();
    if (key === 'c' && !getSelection()?.toString()) void copyText(shown);
    if (key === 's') {
      event.preventDefault();
      void saveFile(shown);
    }
  }
</script>

<svelte:window {onkeydown} />

{#if shown}
  {const { entry, view } = $derived(shown)}
  <div class="page">
    <div class="top">
      <div class="grow">
        <h1>{entry.host}</h1>
        <p class="small-text">{day(entry.began)}, {time(entry.began)}–{time(entry.ended)}, {duration(shown.seconds)}</p>
      </div>
      <button class="button primary" onclick={() => desk.open(entry.host, entry.ip.includes(':'))}><span class="icon small" aria-hidden="true">&#xE768;</span>{t.again}</button>
      <Menu label={t.share} icon={'\uE72D'} items={shareItems(shown)} />
      <button class="delete" aria-label={t.erase} title={t.erase} onclick={remove}><span class="icon">&#xE74D;</span></button>
    </div>
    <InfoBar statement={view.statement} />
    <div class="card chart">
      <TimeChart measurement={shown} />
      {#if view.events.length}
        <ul>
          {#each view.events as { from, to, statement } (from)}
            <li class={statement.level === 'bad' ? 'is-bad' : 'is-warn'}>
              <span class="dot"></span><span class="when">{time(from)}–{time(to)}</span><b>{statement.title}</b><span class="small-text">{statement.text}</span>
            </li>
          {/each}
        </ul>
      {/if}
    </div>
    <RouteTable measurement={shown} />
  </div>
{/if}

<style>
  .page {
    display: flex;
    flex: 1;
    flex-direction: column;
    gap: 12px;
    min-height: 0;
    padding: 0 var(--page-padding) var(--page-padding);
  }

  .top {
    display: flex;
    flex: none;
    align-items: center;
    gap: var(--space);
  }

  h1 {
    overflow: hidden;
    font: 600 20px/28px var(--font-display);
    text-overflow: ellipsis;
    user-select: text;
  }

  .delete {
    display: grid;
    place-items: center;
    width: 34px;
    height: 32px;
    border-radius: var(--radius-control);
  }

  .delete:hover {
    background: var(--subtle);
  }

  .chart {
    flex: none;
    padding: 12px 16px;
  }

  ul {
    max-height: 104px;
    margin-top: 8px;
    overflow: auto;
    list-style: none;
  }

  li {
    display: flex;
    align-items: baseline;
    gap: 10px;
    min-height: 26px;
    white-space: nowrap;
  }

  li .dot {
    align-self: center;
  }

  li b {
    font-weight: 600;
  }

  li .small-text {
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .when {
    font-variant-numeric: tabular-nums;
  }
</style>
