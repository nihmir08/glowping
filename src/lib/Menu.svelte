<script lang="ts" module>
  export interface Item {
    text: string;
    icon?: string;
    keys?: string;
    /** Items with a state show a check mark or its place. */
    checked?: boolean;
    act: () => void;
  }
</script>

<script lang="ts">
  import { tick } from 'svelte';

  /** `null` in the list is a dividing line, a string a heading. */
  let { label, icon, items, compact = false }: { label: string; icon: string; items: (Item | string | null)[]; compact?: boolean } = $props();

  let open = $state(false);
  let root: HTMLElement;
  let list = $state<HTMLElement>();

  const entries = () => [...(list?.querySelectorAll('button') ?? [])];

  async function toggle(event: MouseEvent) {
    open = !open;
    // Opened with the keyboard, the first entry gets the focus.
    if (open && event.detail === 0) {
      await tick();
      entries()[0]?.focus();
    }
  }

  function choose(item: Item) {
    open = false;
    item.act();
  }

  function onkeydown(event: KeyboardEvent) {
    if (!open) return;
    if (event.key === 'Escape') {
      event.stopPropagation();
      open = false;
      root.querySelector('button')?.focus();
    }
    if (event.key !== 'ArrowDown' && event.key !== 'ArrowUp') return;
    event.preventDefault();
    const all = entries();
    const at = all.indexOf(document.activeElement as HTMLButtonElement);
    all.at((at + (event.key === 'ArrowDown' ? 1 : at < 0 ? 0 : -1)) % all.length)?.focus();
  }
</script>

<svelte:window onpointerdown={(event) => open && !root.contains(event.target as Node) && (open = false)} onblur={() => (open = false)} />

<!-- svelte-ignore a11y_no_static_element_interactions -->
<div class="menu" bind:this={root} {onkeydown}>
  <button class={['trigger', { compact }]} aria-haspopup="menu" aria-expanded={open} aria-label={compact ? label : undefined} title={compact ? label : undefined} onclick={toggle}>
    <span class="icon" aria-hidden="true">{icon}</span>
    {#if !compact}{label}<span class="icon small" aria-hidden="true">&#xE70D;</span>{/if}
  </button>
  {#if open}
    <div class="flyout" role="menu" bind:this={list}>
      {#each items as item, i (i)}
        {#if item === null}
          <hr />
        {:else if typeof item === 'string'}
          <div class="heading small-text">{item}</div>
        {:else}
          <button role={item.checked === undefined ? 'menuitem' : 'menuitemradio'} aria-checked={item.checked} onclick={() => choose(item)}>
            <span class="icon" aria-hidden="true">{item.checked === undefined ? item.icon : item.checked ? '\uE73E' : ''}</span>
            {item.text}
            {#if item.keys}<span class="keys">{item.keys}</span>{/if}
          </button>
        {/if}
      {/each}
    </div>
  {/if}
</div>

<style>
  .menu {
    position: relative;
  }

  .trigger {
    display: inline-flex;
    align-items: center;
    gap: var(--space);
    height: 32px;
    padding: 0 11px;
    border-radius: var(--radius-control);
    white-space: nowrap;
  }

  .trigger.compact {
    padding: 0 9px;
  }

  .trigger:hover,
  .trigger[aria-expanded='true'] {
    background: var(--subtle);
  }

  .trigger:active {
    background: var(--subtle-pressed);
    color: var(--text-secondary);
  }

  .flyout {
    position: absolute;
    z-index: 9;
    top: calc(100% + 4px);
    right: 0;
    min-width: 268px;
    padding: 4px;
    border: 1px solid var(--flyout-border);
    border-radius: var(--radius-flyout);
    background: var(--flyout);
    box-shadow: 0 8px 16px var(--shadow);
    animation: drop 0.18s var(--ease);
  }

  @keyframes drop {
    from {
      transform: translateY(-8px);
      opacity: 0;
    }
  }

  .flyout button {
    display: flex;
    align-items: center;
    gap: 12px;
    width: 100%;
    height: 34px;
    padding: 0 11px;
    border-radius: var(--radius-control);
    white-space: nowrap;
  }

  .flyout button:hover {
    background: var(--subtle);
  }

  .flyout .icon {
    width: 16px;
  }

  .heading {
    padding: 8px 11px 4px;
  }

  .keys {
    margin-left: auto;
    padding-left: 20px;
    color: var(--text-tertiary);
    font-size: var(--font-size-small);
  }

  hr {
    margin: 4px -4px;
    border: 0;
    border-top: 1px solid var(--divider);
  }
</style>
