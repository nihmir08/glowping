<script lang="ts">
  import type { Snippet } from 'svelte';
  import type { Statement } from './core';

  /** `children`: a button that helps further. */
  let { statement, children }: { statement: Statement; children?: Snippet } = $props();

  const ICONS = { wait: '\uE916', good: '\uEC61', note: '\uE946', warn: '\uE7BA', bad: '\uEB90' };
</script>

<div class="info {statement.level}" role="status">
  <span class="icon" aria-hidden="true">{ICONS[statement.level]}</span>
  <p><b>{statement.title}</b><span>{statement.text}</span></p>
  {@render children?.()}
</div>

<style>
  .info {
    --state: var(--text-secondary);
    display: flex;
    flex: none;
    gap: 13px;
    min-height: 48px;
    padding: 13px 16px 13px 15px;
    border: 1px solid var(--card-border);
    border-radius: var(--radius-card);
    background: var(--card);
  }

  .good {
    --state: var(--good);
  }

  .warn {
    --state: var(--warn);
    background: var(--warn-background);
  }

  .bad {
    --state: var(--bad);
    background: var(--bad-background);
  }

  .icon {
    margin-top: 2px;
    color: var(--state);
  }

  p {
    display: flex;
    flex: 1;
    flex-wrap: wrap;
    gap: 0 12px;
    font-variant-numeric: tabular-nums;
    user-select: text;
  }

  b {
    font-weight: 600;
  }

  /* As high as the bar allows, without making it higher. */
  .info :global(.button) {
    flex: none;
    margin: -6px -8px -6px 0;
  }
</style>
