<script lang="ts">
  import { onMount } from 'svelte';
  import { outside, type Look, type Statement } from './core';
  import Dialog from './Dialog.svelte';
  import InfoBar from './InfoBar.svelte';
  import type { Measurement } from './measurement.svelte';
  import Ring from './Ring.svelte';
  import { country, ms, percent, t } from './text.svelte';
  import { tools } from './tools.svelte';

  let { measurement }: { measurement: Measurement } = $props();

  /** Once agreed, later checks begin at once. */
  const AGREED = 'outside-agreed';

  let busy = $state(false);
  let looks = $state.raw<Look[]>([]);
  let result = $state.raw<Statement | null>(null);
  const own = $derived(measurement.view?.rows.at(-1));

  async function begin() {
    if (!measurement.info || busy) return;
    localStorage.setItem(AGREED, 'yes');
    [busy, looks, result] = [true, [], null];
    try {
      result = await outside(measurement.info.id, (progress) => (looks = progress));
    } catch (error) {
      result = { level: 'warn', title: t.noResult, text: t.outsideTroubles[String(error)] ?? t.outsideTroubles.failed };
    }
    busy = false;
  }
  onMount(() => void (localStorage.getItem(AGREED) && begin()));
</script>

{#snippet line(place: string, network: string, average: number | null, loss: number | null, waiting: boolean)}
  <li>
    <span class="grow"><b>{place}</b><span class="small-text">{network}</span></span>
    {#if waiting}<Ring />
    {:else if loss === null}<span class="small-text">{t.noResult}</span>
    {:else}<span class="number">{average === null ? '–' : `${ms(average)} ms`}</span><span class={['number', { hit: loss >= 10 }]}>{percent(loss)}</span>{/if}
  </li>
{/snippet}

<Dialog title={t.outside} onclose={() => (tools.outside = null)}>
  {#if result}
    <InfoBar statement={result} />
  {:else if busy}
    <p class="busy"><Ring />{t.outsideBusy}</p>
  {:else}
    <p>{t.outsideWhy(measurement.host)}</p>
    <p class="secondary">{t.outsidePrivacy}</p>
  {/if}
  {#if looks.length}
    <div class="table">
      <div class="head small-text"><span>{t.columns[6]}</span><span>{t.columns[2]}</span></div>
      <ul>
        {@render line(t.you, measurement.host, own?.average ?? null, own?.sent ? own.loss : null, false)}
        {#each looks as { city, country: code, network, average, loss }, i (i)}
          {@render line([city, country(code)].filter(Boolean).join(', '), network, average, loss, busy && loss === null)}
        {/each}
      </ul>
    </div>
  {/if}
  {#snippet buttons()}
    <button class="button primary" disabled={busy} onclick={begin}>{result ? t.again : t.start}</button>
  {/snippet}
</Dialog>

<style>
  .busy {
    display: flex;
    align-items: center;
    gap: 12px;
    min-height: 48px;
  }

  .secondary {
    color: var(--text-secondary);
  }

  ul {
    list-style: none;
  }

  li {
    display: flex;
    align-items: center;
    min-height: 44px;
    border-top: 1px solid var(--divider);
  }

  li span span,
  li b {
    display: block;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  li b {
    font-weight: 600;
  }

  .head {
    display: flex;
    justify-content: flex-end;
    margin-bottom: 4px;
  }

  .number,
  .head span {
    width: 78px;
    font-variant-numeric: tabular-nums;
    text-align: right;
  }

  .hit {
    color: var(--bad);
    font-weight: 600;
  }
</style>
