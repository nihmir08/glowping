<script lang="ts">
  import { hint } from './hint.svelte';

  let width = $state(0);
  const left = $derived(Math.max(8, Math.min(innerWidth - width - 8, hint.x - width / 2)));
</script>

{#if hint.text}
  <div bind:offsetWidth={width} style="left:{left}px;top:{hint.y - 36}px">{hint.text}</div>
{/if}

<style>
  div {
    position: fixed;
    z-index: 10;
    padding: 5px 9px 7px;
    border: 1px solid var(--flyout-border);
    border-radius: var(--radius-control);
    background: var(--flyout);
    box-shadow: 0 4px 8px var(--shadow);
    font-size: var(--font-size-small);
    line-height: 16px;
    white-space: nowrap;
    font-variant-numeric: tabular-nums;
    pointer-events: none;
  }
</style>
