<script lang="ts">
  import { onMount } from 'svelte';
  import { erase, history, type Entry } from './core';
  import { desk } from './tabs.svelte';
  import TargetCard from './TargetCard.svelte';
  import { day, duration, ms, percent, t, time } from './text.svelte';

  const PAGE = 100;

  let filter = $state('');
  let entries = $state.raw<Entry[] | null>(null);
  let more = $state(false);
  let sure = $state(false);
  let input: HTMLInputElement;
  onMount(() => input.focus());

  async function load(older = false) {
    const wanted = filter;
    const found = await history(wanted, older ? entries?.at(-1)?.began : undefined);
    if (wanted !== filter) return;
    entries = older ? [...(entries ?? []), ...found] : found;
    more = found.length === PAGE;
  }
  $effect(() => {
    void filter;
    void load();
  });

  const days = $derived.by(() => {
    const groups: { name: string; entries: Entry[] }[] = [];
    for (const entry of entries ?? []) {
      const name = day(entry.began);
      if (groups.at(-1)?.name !== name) groups.push({ name, entries: [] });
      groups.at(-1)!.entries.push(entry);
    }
    return groups;
  });

  const condition = (entry: Entry) => (entry.average === null ? '' : entry.trouble === 0 && entry.loss < 1 ? 'is-good' : entry.loss < 5 ? 'is-warn' : 'is-bad');
  const result = (entry: Entry) => (entry.average === null ? t.noAnswer : `${ms(entry.average)} ms, ${entry.loss === 0 ? t.noLoss : t.loss(percent(entry.loss))}`);

  async function remove(entry: Entry) {
    await erase(entry.id);
    entries = entries!.filter(({ id }) => id !== entry.id);
  }

  async function removeAll() {
    if (!sure) {
      sure = true;
      setTimeout(() => (sure = false), 4000);
      return;
    }
    sure = false;
    await erase();
    void load();
  }
</script>

<div class="page">
  <div class="column">
    <div class="top">
      <h1>{t.history}</h1>
      {#if entries?.length && !filter}<button class={['button', { sure }]} onclick={removeAll}>{sure ? t.eraseSure : t.eraseAll}</button>{/if}
    </div>
    <label class="search">
      <span class="icon" aria-hidden="true">&#xE721;</span>
      <input bind:this={input} bind:value={filter} placeholder={t.search} aria-label={t.search} spellcheck="false" />
    </label>
    {#each days as { name, entries } (name)}
      <h2>{name}</h2>
      {#each entries as entry (entry.id)}
        <TargetCard
          host={entry.host}
          result={result(entry)}
          when="{time(entry.began)}, {duration((entry.ended - entry.began) / 1000)}"
          state={condition(entry)}
          removeLabel={t.erase}
          onopen={() => desk.showHistory(entry.id)}
          onremove={() => void remove(entry)}
        />
      {/each}
    {:else}
      {#if entries}<p class="empty">{filter ? t.historyNothing : t.historyEmpty}</p>{/if}
    {/each}
    {#if more}<button class="button more" onclick={() => load(true)}>{t.loadMore}</button>{/if}
  </div>
</div>

<style>
  .page {
    display: flex;
    flex: 1;
    justify-content: center;
    overflow: auto;
    padding: 12px var(--page-padding) var(--page-padding);
  }

  .column {
    width: 100%;
    max-width: 720px;
  }

  .top {
    display: flex;
    align-items: center;
    justify-content: space-between;
    min-height: 36px;
    margin-bottom: 14px;
  }

  h1 {
    font: 600 28px/36px var(--font-display);
  }

  h2 {
    margin: 22px 0 8px;
    font-size: var(--font-size);
    font-weight: 600;
  }

  .sure {
    border-color: transparent;
    background: var(--bad);
    color: var(--on-bad);
  }

  .search {
    position: relative;
    display: flex;
    align-items: center;
    gap: 10px;
    height: 36px;
    padding: 0 10px;
    border: 1px solid var(--control-border);
    border-bottom-color: var(--field-underline);
    border-radius: var(--radius-control);
    background: var(--field);
    background-clip: padding-box;
    cursor: text;
  }

  .search:focus-within {
    background: var(--field-focus);
  }

  .search:focus-within::after {
    position: absolute;
    right: -1px;
    bottom: -1px;
    left: -1px;
    height: 2px;
    border-radius: 0 0 var(--radius-control) var(--radius-control);
    background: var(--accent);
    content: '';
  }

  .search .icon {
    color: var(--text-secondary);
  }

  input {
    flex: 1;
    min-width: 0;
    border: 0;
    outline: 0;
    background: none;
    user-select: text;
  }

  input::placeholder,
  .empty {
    color: var(--text-secondary);
  }

  .empty {
    margin-top: 28px;
  }

  .more {
    margin-top: 12px;
  }
</style>
