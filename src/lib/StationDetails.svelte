<script lang="ts">
  import { onMount } from 'svelte';
  import Chart from './Chart.svelte';
  import type { Row, Station } from './core';
  import { rowKey, type Shown } from './measurement.svelte';
  import StationActions from './StationActions.svelte';
  import { t } from './text.svelte';

  let { measurement, row, station }: { measurement: Shown; row: Row; station: Station } = $props();

  const names = $derived(measurement.view?.names ?? {});
  const facts = $derived(
    [
      [t.address, row.ip],
      [t.hostName, row.ip && names[row.ip]],
      [t.network, station.network && [station.network, station.asn && `AS${station.asn}`, station.country].filter(Boolean).join(', ')],
      [t.section, station.part && t.parts[station.part]],
      [t.alsoHere, row.others.map((ip) => names[ip] ?? ip).join(', ')],
    ].filter((fact): fact is [string, string] => !!fact[1]),
  );

  // Opened at the lower edge, the details would otherwise be out of sight.
  let box: HTMLElement;
  onMount(() => box.scrollIntoView({ block: 'nearest', behavior: 'smooth' }));
</script>

<div class="details" bind:this={box}>
  <dl>
    {#each facts as [name, value] (name)}
      <div><dt>{name}</dt><dd>{value}</dd></div>
    {/each}
  </dl>
  {#if station.mark === 'harmless'}<p class="note">{t.harmlessWhy}</p>{/if}
  <Chart {measurement} row={rowKey(row)} size="tall" />
  <StationActions {row} />
</div>

<style>
  .details {
    display: grid;
    gap: 12px;
    padding: 6px 16px 16px;
  }

  dl {
    display: flex;
    flex-wrap: wrap;
    gap: 8px 36px;
    white-space: normal;
    user-select: text;
  }

  dl > div {
    min-width: 0;
  }

  dt {
    color: var(--text-secondary);
    font-size: var(--font-size-small);
    line-height: 16px;
  }

  dd {
    overflow-wrap: anywhere;
  }

  .note {
    white-space: normal;
  }
</style>
