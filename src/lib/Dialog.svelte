<script lang="ts">
  import { onMount, type Snippet } from 'svelte';
  import { t } from './text.svelte';

  /** A dialog in front of the page, as in Windows 11. Escape and the button close it. */
  let { title, closable = true, onclose, children, buttons }: { title: string; closable?: boolean; onclose: () => void; children: Snippet; buttons?: Snippet } = $props();

  let dialog: HTMLDialogElement;
  onMount(() => dialog.showModal());
</script>

<!-- Newer webviews close it with Escape even if `cancel` is prevented, unless the user has clicked just before. -->
<svelte:window onkeydowncapture={(event) => !closable && event.key === 'Escape' && event.preventDefault()} />

<dialog bind:this={dialog} {onclose} oncancel={(event) => !closable && event.preventDefault()} aria-label={title}>
  <div class="content">
    <h2>{title}</h2>
    {@render children()}
  </div>
  <div class="buttons">
    {@render buttons?.()}
    <button class="button" disabled={!closable} onclick={() => dialog.close()}>{t.close}</button>
  </div>
</dialog>

<style>
  dialog {
    width: min(560px, calc(100vw - 40px));
    max-height: calc(100vh - 40px);
    margin: auto;
    overflow: hidden;
    border: 1px solid var(--flyout-border);
    border-radius: var(--radius-flyout);
    background: var(--flyout);
    box-shadow: 0 32px 64px var(--shadow);
    color: var(--text);
    animation: appear 0.16s var(--ease);
  }

  dialog[open] {
    display: flex;
    flex-direction: column;
  }

  dialog::backdrop {
    background: rgba(0, 0, 0, 0.3);
  }

  @keyframes appear {
    from {
      transform: scale(1.04);
      opacity: 0;
    }
  }

  .content {
    display: flex;
    flex-direction: column;
    gap: 14px;
    min-height: 0;
    padding: 22px 24px 24px;
    overflow: auto;
  }

  h2 {
    font: 600 20px/28px var(--font-display);
  }

  .buttons {
    display: grid;
    flex: none;
    grid-auto-columns: 1fr;
    grid-auto-flow: column;
    gap: var(--space);
    padding: 20px 24px;
    border-top: 1px solid var(--divider);
    background: var(--window-solid);
  }

  .buttons :global(.button) {
    justify-content: center;
  }

  /* A lone button stays on the right. */
  .buttons > :global(.button:only-child) {
    width: 50%;
    justify-self: end;
  }
</style>
