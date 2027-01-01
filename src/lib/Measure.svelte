<script lang="ts">
  import InfoBar from './InfoBar.svelte';
  import MapView from './MapView.svelte';
  import type { Measurement } from './measurement.svelte';
  import Menu from './Menu.svelte';
  import MoreMenu from './MoreMenu.svelte';
  import RoutePath from './RoutePath.svelte';
  import RouteTable from './RouteTable.svelte';
  import { copyText, saveFile, shareItems } from './share';
  import { statementOf } from './status';
  import { desk } from './tabs.svelte';
  import TargetField from './TargetField.svelte';
  import { tools } from './tools.svelte';
  import { clock, ms, percent, t } from './text.svelte';
  import ViewMenu from './ViewMenu.svelte';

  let { measurement }: { measurement: Measurement } = $props();

  let host = $state('');
  let field: TargetField;

  // The field follows the measurement: from the typed address to the cleaned host name.
  $effect(() => void (host = measurement.host));
  const changed = $derived(host.trim() !== measurement.host);
  const stoppable = $derived(measurement.running && !changed);

  function onkeydown(event: KeyboardEvent) {
    if (!event.ctrlKey || event.altKey) return;
    const key = event.key.toLowerCase();
    if (key === 'l') field.focus();
    // Selected text is copied as usual.
    const input = document.activeElement;
    const selected = getSelection()?.toString() || (input instanceof HTMLInputElement && input.selectionStart !== input.selectionEnd);
    if (key === 'c' && !selected) void copyText(measurement);
    if (key === 's') {
      event.preventDefault();
      void saveFile(measurement);
    }
  }

  /** Both versions of IP side by side: the measured one from the table, the other measured along with it. */
  const versions = $derived.by(() => {
    const { info, view } = measurement;
    if (!info) return [];
    const row = view?.rows.at(-1);
    const current = { v6: info.v6, average: row?.average ?? null, loss: row?.loss ?? 0 };
    return [current, ...(view?.other ? [view.other] : info.both ? [{ v6: !info.v6, average: null, loss: 0 }] : [])].sort((a, b) => Number(a.v6) - Number(b.v6));
  });

  const begin = () => host.trim() && void measurement.start(host, !changed && measurement.info?.v6);
  const act = () => (stoppable ? void measurement.stop() : begin());
</script>

<svelte:window {onkeydown} />

<div class="sheet">
  <div class="command">
    <TargetField bind:this={field} bind:value={host} onenter={begin} />
    <button class="button primary act" onclick={act}>
      <span class="icon small" aria-hidden="true">{stoppable ? '\uE71A' : '\uE768'}</span>{stoppable ? t.stop : t.start}
    </button>
    <span class="grow"></span>
    <ViewMenu />
    {#if measurement.view}<Menu label={t.share} icon={'\uE72D'} items={shareItems(measurement)} />{/if}
    <MoreMenu {measurement} />
  </div>
  <InfoBar statement={statementOf(measurement)}>
    {#if measurement.running && measurement.view?.next === 'outside'}
      <button class="button" onclick={() => (tools.outside = measurement)}>{t.outside}</button>
    {:else if measurement.running && measurement.view?.next === 'port'}
      <button class="button" onclick={() => (tools.ports = { host: measurement.host, v6: !!measurement.info?.v6 })}>{t.ports}</button>
    {:else if measurement.running && measurement.view?.next === 'load'}
      <button class="button" onclick={() => (tools.load = { measurement })}>{t.loadTest}</button>
    {/if}
  </InfoBar>
  {#if desk.detail === 'route'}<RoutePath {measurement} />{:else if desk.detail === 'map'}<MapView {measurement} />{:else}<RouteTable {measurement} />{/if}
  <footer class="status small-text">
    <span class={['dot', measurement.running && 'is-good']}></span>
    <span>{measurement.running ? t.everySecond : t.stopped}</span>
    <span class="time">{t.minutes(clock(measurement.seconds))}</span>
    <span class="grow"></span>
    {#if measurement.view?.reference?.average}
      {const { name, average, loss } = $derived(measurement.view.reference)}
      <span class="comparison" title={t.comparisonWhy(name)}>{t.comparison}: {name} {ms(average)} ms{#if loss >= 2}, <b>{t.loss(percent(loss))}</b>{/if}</span>
    {/if}
    <div class="versions" role={versions.length > 1 ? 'radiogroup' : undefined} aria-label="IP">
      {#each versions as { v6, average, loss } (v6)}
        {const label = $derived(v6 ? 'IPv6' : 'IPv4')}
        {const chosen = $derived(v6 === measurement.info?.v6)}
        {#snippet result()}{label}{#if average !== null}&nbsp;{ms(average)} ms{#if loss >= 2}, <b>{t.loss(percent(loss))}</b>{/if}{/if}{/snippet}
        {#if versions.length > 1}
          <button role="radio" aria-checked={chosen} title={chosen ? undefined : t.switchTo(label)} onclick={() => chosen || measurement.start(measurement.host, v6)}>{@render result()}</button>
        {:else}
          <span>{@render result()}</span>
        {/if}
      {/each}
    </div>
  </footer>
</div>

<style>
  .act {
    min-width: 100px;
    justify-content: center;
  }

  .time {
    font-variant-numeric: tabular-nums;
  }

  .comparison,
  .versions {
    font-variant-numeric: tabular-nums;
    white-space: nowrap;
  }

  footer b {
    color: var(--bad);
    font-weight: 600;
  }

  .versions {
    display: flex;
    gap: 2px;
  }

  @media (width < 760px) {
    .comparison {
      display: none;
    }
  }

  .versions button {
    position: relative;
    height: 26px;
    padding: 0 10px;
    border-radius: var(--radius-control);
  }

  .versions button:hover {
    background: var(--subtle);
  }

  .versions [aria-checked='true'] {
    color: var(--text);
  }

  .versions [aria-checked='true']::after {
    position: absolute;
    bottom: 1px;
    left: calc(50% - 8px);
    width: 16px;
    height: 3px;
    border-radius: 2px;
    background: var(--accent);
    content: '';
  }
</style>
