<script lang="ts">
  import Chart from './Chart.svelte';
  import { hint } from './hint.svelte';
  import Legend from './Legend.svelte';
  import { LOST, rowKey, type Measurement } from './measurement.svelte';
  import { followPackets, Journey } from './packets.svelte';
  import StationActions from './StationActions.svelte';
  import { brokenFrom, known, results, stationName } from './stations';
  import { ms, percent, t } from './text.svelte';

  /** The way through the networks as a line from home to the target. */
  let { measurement }: { measurement: Measurement } = $props();

  const view = $derived(measurement.view);

  const broken = $derived(brokenFrom(measurement));

  /** Title and explanation wherever another network begins, `null` within one. */
  const zones = $derived.by(() => {
    if (!view) return [];
    const keys: (string | null)[] = [];
    view.stations.forEach(({ part, network }, i) => {
      // Unannounced addresses inside a network have no name of their own.
      const same = part && !network && part !== 'target' && view.stations[i - 1]?.part === part;
      keys.push(!part ? null : same ? keys[i - 1] : `${part} ${network ?? ''}`);
    });
    // Whoever is silent between two stations of a network belongs to it. Otherwise nobody knows.
    keys.forEach((key, i) => {
      if (key === null && i && keys[i - 1] === keys.slice(i).find((next) => next !== null)) keys[i] = keys[i - 1];
    });
    return view.stations.map(({ part, network }, i) => {
      if (i && keys[i] === keys[i - 1]) return null;
      if (!part) return ['', ''];
      const [own, explanation] = t.zones[part];
      const title = own || network;
      return title ? [title, explanation] : [t.parts[part], ''];
    });
  });

  /** Where most response times lie. Single outliers would squeeze everything else together. */
  const spreads = $derived(
    view?.rows.map((row) => {
      const times = [...results(measurement, rowKey(row))].filter((value) => value !== LOST).sort((a, b) => a - b);
      const at = (share: number) => times[Math.round((times.length - 1) * share)];
      return times.length ? { from: at(0.05), middle: at(0.5), to: at(0.95) } : null;
    }) ?? [],
  );
  const scale = $derived(Math.max(30, ...spreads.map((spread) => spread?.to ?? 0)) * 1.05);

  // The chart below shows the target or the station that was clicked.
  let chosen = $state<number | null>(null);
  $effect(() => {
    void measurement.host;
    chosen = null;
  });
  const below = $derived.by(() => {
    if (!view?.rows.length) return null;
    const found = view.rows.findIndex((row) => rowKey(row) === chosen);
    const at = found < 0 ? view.rows.length - 1 : found;
    return { row: view.rows[at], station: view.stations[at] };
  });

  function choose(key: number) {
    if (!getSelection()?.toString()) chosen = chosen === key || key === 0 ? null : key;
  }

  function onkeydown(event: KeyboardEvent, key: number) {
    if (event.key !== 'Enter' && event.key !== ' ') return;
    event.preventDefault();
    choose(key);
  }

  // Every packet to the target travels along the line, and a lost one ends where the loss begins.
  let path = $state<HTMLElement>();
  let arriving = $state<HTMLElement>();
  let lost = $state<HTMLElement>();
  const journey = new Journey();
  followPackets(() => measurement, (isLost) => {
    const dot = isLost ? lost : arriving;
    const stops = path?.querySelectorAll<HTMLElement>('.hop');
    if (!dot || !stops?.length) return;
    const height = (i: number) => stops[i].offsetTop + stops[i].offsetHeight / 2;
    const [from, to] = [height(0), height(isLost ? Math.min(broken, stops.length - 1) : stops.length - 1)];
    const arrival = isLost ? 0.6 : 0.92;
    journey.start(dot, 850, (share) => {
      const way = Math.min(1, share / arrival);
      const fading = Math.max(0, (share - arrival) / (1 - arrival));
      // Starts and stops gently.
      const at = from + (to - from) * way * way * (3 - 2 * way);
      return { transform: `translateY(${at}px) scale(${isLost ? 1 + fading * 1.6 : 1})`, opacity: 1 - fading };
    });
  });
</script>

<div class="card frame">
  {#if view}
    <div class={['path', measurement.statement?.level === 'bad' ? 'trouble-bad' : 'trouble-warn']} bind:this={path}>
      {#each view.rows as row, i (rowKey(row))}
        {const station = $derived(view.stations[i])}
        {const title = $derived(stationName(measurement, row, station))}
        {const spread = $derived(spreads[i])}
        {const key = $derived(rowKey(row))}
        <div
          class={['hop', { first: !i, silent: !row.received, target: row.target, broken: i >= broken, border: i > 0 && zones[i], chosen: chosen === key }]}
          role="button"
          tabindex={known(row) ? 0 : -1}
          aria-pressed={chosen === key}
          aria-disabled={!known(row)}
          onclick={() => known(row) && choose(key)}
          onkeydown={(event) => known(row) && onkeydown(event, key)}
        >
          <div class="zone">{#if zones[i]}<b>{zones[i]![0]}</b><span class="small-text">{zones[i]![1]}</span>{/if}</div>
          <div class="rail"><span></span></div>
          <div class="station">
            <span class="name" title={(row.ip && view.names[row.ip]) || undefined}>{title}</span>
            {#if row.ip && row.ip !== title}<span class="extra address">{row.ip}</span>{/if}
            {#if i === broken && !row.target}<span class="extra begins">{t.lossBegins}</span>{/if}
            {#if station.mark === 'harmless'}<span class="extra rarely" title={t.harmlessWhy}>{t.rarely}</span>{/if}
          </div>
          <div
            class="band"
            role="presentation"
            onmousemove={(event) => spread && hint.show(t.mostly(ms(spread.from), ms(spread.to)), event.clientX, event.currentTarget.getBoundingClientRect().top)}
            onmouseleave={() => hint.hide()}
          >
            {#if spread}
              <i style="left:{(spread.from / scale) * 100}%;width:{((spread.to - spread.from) / scale) * 100}%"></i>
              <u style="left:{(spread.middle / scale) * 100}%"></u>
            {/if}
          </div>
          <div class="number" title={t.columnHelp[6]}>{#if known(row) && row.average !== null}{ms(row.average)} ms{/if}</div>
          <div class={['number', 'loss', { hit: station.mark === 'hit' }]} title={t.columnHelp[2]}>{#if known(row) && row.sent}{percent(row.loss)}{/if}</div>
        </div>
      {/each}
      <span class="packet" bind:this={arriving}></span>
      <span class="packet lost" bind:this={lost}></span>
    </div>
  {/if}
</div>
{#if below}
  <div class="card below">
    <div class="head">
      <b>{stationName(measurement, below.row, below.station)}</b>
      {#if below.row.ip}<span class="small-text address">{below.row.ip}</span>{/if}
      {#if !below.row.target}<StationActions row={below.row} />{/if}
      <span class="grow"></span>
      <Legend />
    </div>
    <Chart {measurement} row={rowKey(below.row)} size="tall" />
  </div>
{/if}

<style>
  .frame {
    flex: 1;
    min-height: 0;
    overflow: auto;
    container-type: inline-size;
  }

  .path {
    --zone: 150px;
    position: relative;
    display: flex;
    flex-direction: column;
    min-height: 100%;
    font-variant-numeric: tabular-nums;
  }

  .trouble-bad {
    --trouble: var(--bad);
  }

  .trouble-warn {
    --trouble: var(--warn);
  }

  .hop {
    --rail: var(--good);
    display: grid;
    flex: 1;
    grid-template-columns: var(--zone) 30px minmax(0, 1fr) 260px 90px 76px;
    align-items: center;
    min-height: 36px;
    max-height: 72px;
  }

  .hop.broken {
    --rail: var(--trouble);
  }

  .hop.border {
    border-top: 1px solid var(--divider);
  }

  .hop:not([aria-disabled='true']):hover,
  .hop.chosen {
    background: var(--subtle);
  }

  .hop:focus-visible {
    outline-offset: -2px;
  }

  .zone {
    min-width: 0;
    padding-left: 16px;
    line-height: 17px;
  }

  .zone b,
  .zone span {
    display: block;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .zone b {
    font-weight: 600;
  }

  .rail {
    position: relative;
    display: grid;
    place-items: center;
    height: 100%;
  }

  .rail::before {
    position: absolute;
    top: -1px;
    bottom: 0;
    left: calc(50% - 1.5px);
    width: 3px;
    background: var(--rail);
    content: '';
  }

  .first .rail::before {
    top: 50%;
  }

  .target .rail::before {
    bottom: 50%;
  }

  .first.target .rail::before {
    display: none;
  }

  .rail span {
    position: relative;
    width: 13px;
    height: 13px;
    border: 3px solid var(--rail);
    border-radius: 50%;
    background: var(--flyout);
  }

  .target .rail span {
    width: 17px;
    height: 17px;
    background: var(--rail);
  }

  .silent .rail span {
    width: 9px;
    height: 9px;
    border: 2px solid var(--text-tertiary);
  }

  .silent.target .rail span {
    width: 17px;
    height: 17px;
    background: var(--flyout);
  }

  .station {
    display: flex;
    align-items: baseline;
    gap: 10px;
    min-width: 0;
    padding-left: 10px;
    white-space: nowrap;
  }

  .name {
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .target .name {
    font-weight: 600;
  }

  .silent:not(.target) .name {
    color: var(--text-tertiary);
  }

  .extra {
    flex: none;
    color: var(--text-tertiary);
    font-size: var(--font-size-small);
  }

  .extra.begins {
    color: var(--trouble);
  }

  /* The explanation gives way first. */
  .extra.rarely {
    flex: 0 1 auto;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .band {
    position: relative;
    align-self: stretch;
    margin: 0 8px;
  }

  .band i,
  .band u {
    position: absolute;
    top: 50%;
    border-radius: 2px;
    background: var(--chart-line);
  }

  .band i {
    min-width: 4px;
    height: 4px;
    margin-top: -2px;
    opacity: 0.4;
  }

  .band u {
    width: 3px;
    height: 12px;
    margin: -6px 0 0 -1px;
  }

  .number {
    padding-right: 16px;
    text-align: right;
    white-space: nowrap;
  }

  .loss {
    color: var(--text-secondary);
  }

  .loss.hit {
    color: var(--bad);
    font-weight: 600;
  }

  .packet {
    position: absolute;
    top: -4.5px;
    left: calc(var(--zone) + 15px - 4.5px);
    width: 9px;
    height: 9px;
    border-radius: 50%;
    background: var(--accent);
    opacity: 0;
    pointer-events: none;
    will-change: transform, opacity;
  }

  .packet.lost {
    background: var(--chart-loss);
  }

  .below {
    flex: none;
    padding: 8px 16px;
  }

  .head {
    display: flex;
    align-items: center;
    gap: 10px;
    height: 32px;
    margin-bottom: 4px;
    white-space: nowrap;
  }

  .head b {
    overflow: hidden;
    font-weight: 600;
    text-overflow: ellipsis;
  }

  .head .address {
    user-select: text;
  }

  @container (width < 900px) {
    .hop {
      grid-template-columns: var(--zone) 30px minmax(0, 1fr) 160px 90px 76px;
    }
  }

  @container (width < 720px) {
    .path {
      --zone: 128px;
    }

    .hop {
      grid-template-columns: var(--zone) 30px minmax(0, 1fr) 84px 68px;
    }

    .band,
    .address {
      display: none;
    }
  }

  /* In a low window the line is more important than the chart. */
  @media (height < 560px) {
    .below {
      display: none;
    }
  }
</style>
