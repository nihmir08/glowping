<script lang="ts">
  import Chart from './Chart.svelte';
  import InfoBar from './InfoBar.svelte';
  import Legend from './Legend.svelte';
  import { LOST } from './measurement.svelte';
  import MoreMenu from './MoreMenu.svelte';
  import { latest } from './stations';
  import { condition, overall, statementOf } from './status';
  import { desk, type Tab } from './tabs.svelte';
  import TargetField from './TargetField.svelte';
  import { ms, percent, t } from './text.svelte';
  import ViewMenu from './ViewMenu.svelte';

  /** All targets at once, one below the other. */
  let host = $state('');
  let field: TargetField;

  const running = $derived(desk.lanes.some(({ measurement }) => measurement.running));

  function add() {
    if (!host.trim()) return field.focus();
    desk.open(host);
    host = '';
  }

  function onkeydown(event: KeyboardEvent) {
    if (!event.ctrlKey || event.altKey || (event.key.toLowerCase() !== 'l' && event.key.toLowerCase() !== 't')) return;
    event.preventDefault();
    field.focus();
  }

  function act(event: MouseEvent, tab: Tab, what: 'toggle' | 'close') {
    // Not meant for the lane below.
    event.stopPropagation();
    const { measurement } = tab;
    if (what === 'close') desk.close(tab);
    else if (measurement.running) measurement.stop();
    else void measurement.start(measurement.host, measurement.info?.v6);
  }
</script>

<svelte:window {onkeydown} />

<div class="sheet">
  <div class="command">
    <TargetField bind:this={field} bind:value={host} placeholder={t.newTab} onenter={add} />
    <button class="button primary" onclick={add}><span class="icon small" aria-hidden="true">&#xE710;</span>{t.add}</button>
    <span class="grow"></span>
    <ViewMenu />
    <MoreMenu />
  </div>
  <InfoBar statement={overall(desk.lanes.map(({ measurement }) => measurement))} />
  <div class="lanes">
    {#each desk.lanes as tab (tab.key)}
      {const { measurement } = $derived(tab)}
      {const target = $derived(measurement.view?.rows.at(-1))}
      {const ping = $derived(latest(measurement, 0))}
      <!-- The name is the button for keyboards; its click arrives here as well. -->
      <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
      <div class="lane card" onclick={() => desk.zoom(tab)}>
        <span class={['dot', condition(measurement)]}></span>
        <button class="who">
          <b>{measurement.host}</b>
          <span class="small-text">{measurement.running || measurement.problem ? statementOf(measurement).title : t.stopped}</span>
        </button>
        <div class="chart"><Chart {measurement} row={0} size="fill" /></div>
        <div class="value"><span class="small-text">{t.ping}</span><span class={{ hit: ping === LOST }}>{ping === LOST ? t.lost : ping === null ? '–' : `${ms(ping)} ms`}</span></div>
        <div class="value"><span class="small-text">{t.columns[2]}</span><span class={{ hit: measurement.view?.stations.at(-1)?.mark === 'hit' }}>{target?.sent ? percent(target.loss) : '–'}</span></div>
        <div class="tools">
          <button aria-label={measurement.running ? t.stop : t.start} title={measurement.running ? t.stop : t.start} onclick={(event) => act(event, tab, 'toggle')}>
            <span class="icon small">{measurement.running ? '\uE71A' : '\uE768'}</span>
          </button>
          <button aria-label={t.remove} title={t.remove} onclick={(event) => act(event, tab, 'close')}><span class="icon small">&#xE8BB;</span></button>
        </div>
      </div>
    {/each}
  </div>
  <footer class="status small-text">
    <span class={['dot', running && 'is-good']}></span>
    <span>{running ? t.everySecond : t.stopped}</span>
    <span class="grow"></span>
    <Legend />
  </footer>
</div>

<style>
  .lanes {
    display: flex;
    flex: 1;
    flex-direction: column;
    gap: 4px;
    min-height: 0;
    overflow: auto;
    container-type: inline-size;
  }

  .lane {
    display: grid;
    flex: 1 0 76px;
    grid-template: minmax(0, 1fr) / 8px 190px minmax(0, 1fr) 76px 66px 60px;
    align-items: center;
    gap: 14px;
    min-height: 76px;
    max-height: 220px;
    padding: 8px 10px 8px 16px;
    font-variant-numeric: tabular-nums;
  }

  .lane:hover {
    background: var(--card-hover);
  }

  .who {
    min-width: 0;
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
    align-self: stretch;
    min-width: 0;
  }

  .value {
    text-align: right;
    white-space: nowrap;
  }

  .value span {
    display: block;
  }

  .value .hit {
    color: var(--bad);
    font-weight: 600;
  }

  .tools {
    display: flex;
    gap: 4px;
    opacity: 0;
  }

  .lane:hover .tools,
  .lane:focus-within .tools {
    opacity: 1;
  }

  .tools button {
    display: grid;
    place-items: center;
    width: 28px;
    height: 28px;
    border-radius: var(--radius-control);
    color: var(--text-secondary);
  }

  .tools button:hover {
    background: var(--subtle);
    color: var(--text);
  }

  @container (width < 760px) {
    .lane {
      grid-template-columns: 8px 130px minmax(0, 1fr) 68px 56px 60px;
      gap: 10px;
    }
  }
</style>
