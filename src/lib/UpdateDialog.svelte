<script lang="ts">
  import { boot } from './core';
  import Dialog from './Dialog.svelte';
  import { t } from './text.svelte';
  import { updates } from './updates.svelte';

  /** The changes are written as a list with a few headings. */
  const lines = $derived(
    (updates.newer?.notes ?? '')
      .replaceAll(/\*\*|`/g, '')
      .split('\n')
      .map((line) => line.trim())
      .filter(Boolean)
      .map((line) => ({ kind: /^#+ /.test(line) ? 'heading' : /^[-*] /.test(line) ? 'point' : 'text', text: line.replace(/^(#+|[-*]) /, '') })),
  );
  const share = $derived(updates.download?.total ? updates.download.done / updates.download.total : undefined);
</script>

<Dialog title={t.updateTitle(updates.newer?.version ?? '')} closable={!updates.download} onclose={() => (updates.open = false)}>
  <p>{t.updateText(boot.version)}</p>
  {#if lines.length}
    <div class="card notes">
      {#each lines as { kind, text }, i (i)}
        <p class={kind}>{text}</p>
      {/each}
    </div>
  {/if}
  {#if updates.problem}<p class="problem" role="alert">{t.updateTroubles[updates.problem] ?? t.updateTroubles.failed}</p>{/if}
  {#if updates.download}<progress value={share} aria-label={t.updateLoading}></progress>{/if}
  <p class="small-text">{updates.download ? t.updateLoading : t.updateHint}</p>
  {#snippet buttons()}
    <button class="button primary" disabled={!!updates.download} onclick={() => updates.install()}>{t.updateInstall}</button>
  {/snippet}
</Dialog>

<style>
  .notes {
    max-height: 240px;
    padding: 12px 16px;
    overflow: auto;
    user-select: text;
  }

  .heading {
    margin: 10px 0 4px;
    font-weight: 600;
  }

  .heading:first-child {
    margin-top: 0;
  }

  .point {
    position: relative;
    padding: 2px 0 2px 16px;
  }

  .point::before {
    position: absolute;
    left: 3px;
    content: '•';
  }

  .problem {
    color: var(--bad);
  }
</style>
