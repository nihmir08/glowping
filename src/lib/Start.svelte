<script lang="ts">
  import { onMount } from 'svelte';
  import { forget, type Recent } from './core';
  import MoreMenu from './MoreMenu.svelte';
  import { desk } from './tabs.svelte';
  import TargetCard from './TargetCard.svelte';
  import TargetField from './TargetField.svelte';
  import { day, ms, percent, t, time } from './text.svelte';

  const SUGGESTIONS = [
    ['1.1.1.1', 'Cloudflare'],
    ['8.8.8.8', 'Google'],
    ['github.com', 'GitHub'],
  ];

  let host = $state('');
  let field: TargetField;
  onMount(() => field.focus());

  const begin = () => host.trim() && desk.open(host);

  const condition = (entry: Recent) => (entry.average === null ? '' : entry.loss < 1 ? 'is-good' : entry.loss < 10 ? 'is-warn' : 'is-bad');

  function result(entry: Recent) {
    if (entry.average === null) return entry.loss > 0 ? t.noAnswer : t.notMeasured;
    return `${ms(entry.average)} ms, ${entry.loss === 0 ? t.noLoss : t.loss(percent(entry.loss))}`;
  }

  async function remove(entry: Recent) {
    desk.recent = await forget(entry.host);
  }
</script>

<div class="page">
  <div class="column">
    <h1>{t.question}</h1>
    <div class="ask">
      <TargetField bind:this={field} bind:value={host} large onenter={begin} />
      <button class="button primary" onclick={begin}>{t.start}</button>
    </div>

    <div class="heading">
      <h2>{desk.recent.length ? t.recent : t.suggestions}</h2>
      <button class="past" onclick={() => desk.showHistory()}><span class="icon" aria-hidden="true">&#xE81C;</span>{t.history}</button>
      <MoreMenu />
    </div>
    {#each desk.recent as entry (entry.host)}
      <TargetCard
        host={entry.host}
        result={result(entry)}
        when="{day(entry.at)}, {time(entry.at)}"
        state={condition(entry)}
        removeLabel={t.remove}
        onopen={() => desk.open(entry.host)}
        onremove={() => void remove(entry)}
      />
    {:else}
      {#each SUGGESTIONS as [address, name] (address)}
        <button class="suggestion card" onclick={() => desk.open(address)}>
          <span class="icon" aria-hidden="true">&#xE768;</span>
          <span><span class="host">{address}</span><span class="small-text">{name}</span></span>
        </button>
      {/each}
    {/each}
  </div>
</div>

<style>
  .page {
    display: flex;
    flex: 1;
    justify-content: center;
    overflow: auto;
    padding: clamp(16px, 9vh, 74px) var(--page-padding) var(--page-padding);
  }

  .column {
    width: 100%;
    max-width: 560px;
  }

  h1 {
    margin-bottom: 16px;
    font: 600 28px/36px var(--font-display);
  }

  .heading {
    display: flex;
    align-items: center;
    gap: 2px;
    margin: 22px 0 6px;
  }

  h2 {
    flex: 1;
    font-size: var(--font-size);
    font-weight: 600;
  }

  .past {
    display: flex;
    align-items: center;
    gap: var(--space);
    height: 32px;
    padding: 0 11px;
    border-radius: var(--radius-control);
  }

  .past:hover {
    background: var(--subtle);
  }

  .ask {
    display: flex;
    gap: var(--space);
  }

  .ask .button {
    height: 36px;
  }

  .suggestion {
    display: flex;
    align-items: center;
    gap: 14px;
    width: 100%;
    min-height: 54px;
    margin-bottom: 3px;
    padding: 6px 16px;
  }

  .suggestion:hover {
    background: var(--card-hover);
  }

  .suggestion .icon {
    color: var(--accent);
  }

  .suggestion .host,
  .suggestion .small-text {
    display: block;
  }
</style>
