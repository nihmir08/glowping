<script lang="ts">
  import type { Row } from './core';
  import { desk } from './tabs.svelte';
  import { t } from './text.svelte';

  let { row }: { row: Row } = $props();

  let copied = $state(false);
  async function copy() {
    await navigator.clipboard.writeText(row.ip!);
    copied = true;
    setTimeout(() => (copied = false), 1500);
  }
</script>

{#if row.ip}
  <div class="actions">
    <button class="button" onclick={copy}><span class="icon small" aria-hidden="true">{copied ? '\uE73E' : '\uE8C8'}</span>{copied ? t.copied : t.copyAddress}</button>
    {#if !row.target}<button class="button" onclick={() => desk.open(row.ip!)}><span class="icon small" aria-hidden="true">&#xE768;</span>{t.measureOnly}</button>{/if}
  </div>
{/if}

<style>
  .actions {
    display: flex;
    flex-wrap: wrap;
    gap: var(--space);
  }
</style>
