<script lang="ts">
  import Chart from './Chart.svelte';
  import type { Row } from './core';
  import { rowKey, type Shown } from './measurement.svelte';
  import StationDetails from './StationDetails.svelte';
  import { known, stationName } from './stations';
  import { ms, percent, t } from './text.svelte';

  let { measurement }: { measurement: Shown } = $props();

  const view = $derived(measurement.view);
  const lines = $derived(view?.rows.map((row, i) => ({ row, station: view.stations[i], key: rowKey(row) })) ?? []);
  let opened = $state<number | null>(null);

  // A new target starts with everything closed.
  $effect(() => {
    void measurement.host;
    opened = null;
  });

  function toggle(row: Row, key: number) {
    // Marking an address with the mouse is not a click.
    if (known(row) && !getSelection()?.toString()) opened = opened === key ? null : key;
  }

  function onkeydown(event: KeyboardEvent, row: Row, key: number) {
    if (event.target !== event.currentTarget || (event.key !== 'Enter' && event.key !== ' ')) return;
    event.preventDefault();
    toggle(row, key);
  }
</script>

<div class="card frame">
  <table>
    <thead>
      <tr>
        {#each t.columns as column, i (column)}<th class="c{i}" title={t.columnHelp[i] || undefined}>{column}</th>{/each}
      </tr>
    </thead>
    <tbody>
      {#each lines as { row, station, key } (key)}
        {const title = $derived(stationName(measurement, row, station))}
        {const address = $derived(row.ip ?? (row.target ? measurement.ip : null))}
        <tr
          class={['line', { silent: !known(row), target: row.target, open: opened === key }]}
          tabindex={known(row) ? 0 : undefined}
          aria-expanded={known(row) ? opened === key : undefined}
          onclick={() => toggle(row, key)}
          onkeydown={(event) => onkeydown(event, row, key)}
        >
          <td class="c0">{row.nr ?? ''}</td>
          <td class="c1">
            <div class="station">
              <span class="name" title={(row.ip && view?.names[row.ip]) || undefined}>{title}</span>
              {#if address && address !== title}<span class="extra address">{address}</span>{/if}
              {#if station.mark === 'harmless'}<span class="extra" title={t.harmlessWhy}>{t.harmless}</span>{/if}
            </div>
          </td>
          <td class={['c2', station.mark === 'hit' ? 'hit' : station.mark === 'harmless' && 'soft']}>{row.sent && known(row) ? percent(row.loss) : '–'}</td>
          <td class="c3">{known(row) ? row.sent : '–'}</td>
          <td class="c4">{known(row) ? row.received : '–'}</td>
          <td class="c5">{ms(row.best)}</td>
          <td class="c6">{ms(row.average)}</td>
          <td class="c7">{ms(row.worst)}</td>
          <td class="c8">{ms(row.last)}</td>
          <td class="c9">{ms(row.jitter)}</td>
          <td class="c10">{#if known(row)}<Chart {measurement} row={key} />{/if}</td>
        </tr>
        {#if opened === key}
          <tr class="more"><td colspan="11"><StationDetails {measurement} {row} {station} /></td></tr>
        {/if}
      {/each}
    </tbody>
  </table>
</div>

<style>
  .frame {
    flex: 1;
    min-height: 0;
    overflow: auto;
    container-type: inline-size;
  }

  table {
    width: 100%;
    border-collapse: collapse;
    font-variant-numeric: tabular-nums;
  }

  th,
  td {
    padding: 0 10px;
    text-align: right;
    white-space: nowrap;
  }

  th {
    height: 36px;
    border-bottom: 1px solid var(--divider);
    color: var(--text-secondary);
    font-size: var(--font-size-small);
    font-weight: 400;
  }

  td {
    height: var(--row-height);
  }

  .line:not(.silent):hover,
  .open,
  .more {
    background: var(--subtle);
  }

  .line:focus-visible {
    outline-offset: -2px;
  }

  .more td {
    height: auto;
    padding: 0;
    text-align: left;
  }

  .c0 {
    width: 48px;
    padding-left: 16px;
    color: var(--text-secondary);
    text-align: left;
  }

  /* Takes the remaining width and shortens long names instead of pushing the numbers out. */
  .c1 {
    width: 100%;
    max-width: 0;
    text-align: left;
  }

  .c10 {
    padding-right: 16px;
  }

  .station {
    display: flex;
    align-items: baseline;
    gap: 10px;
  }

  .name,
  .address {
    user-select: text;
  }

  .name {
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .extra {
    flex: none;
    color: var(--text-tertiary);
    font-size: var(--font-size-small);
  }

  .target .name {
    font-weight: 600;
  }

  .silent td {
    color: var(--text-tertiary);
  }

  .c2.hit {
    color: var(--bad);
    font-weight: 600;
  }

  .c2.soft {
    color: var(--text-tertiary);
  }

  /* On narrow windows the less important columns step back. */
  @container (width < 960px) {
    .c3,
    .c4 {
      display: none;
    }
  }

  @container (width < 800px) {
    .c7,
    .c9 {
      display: none;
    }
  }

  @container (width < 660px) {
    .c5,
    .address {
      display: none;
    }
  }
</style>
