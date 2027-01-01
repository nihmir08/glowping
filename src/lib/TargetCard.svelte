<script lang="ts">

  /** A target with its result, in the list of recent targets and in the history. */
  interface Props {
    host: string;
    result: string;
    when: string;
    state: '' | 'is-good' | 'is-warn' | 'is-bad';
    removeLabel: string;
    onopen: () => void;
    onremove: () => void;
  }
  let { host, result, when, state, removeLabel, onopen, onremove }: Props = $props();
</script>

<div class={['entry card', state]}>
  <button class="open" onclick={onopen} onkeydown={(event) => event.key === 'Delete' && onremove()}>
    <span class="dot"></span>
    <span class="grow"><span class="host">{host}</span><span class="small-text">{result}</span></span>
    <span class="small-text when">{when}</span>
  </button>
  <button class="remove" tabindex="-1" aria-label={removeLabel} title={removeLabel} onclick={onremove}><span class="icon small">&#xE8BB;</span></button>
</div>

<style>
  .entry {
    position: relative;
    margin-bottom: 3px;
  }

  .entry:hover {
    background: var(--card-hover);
  }

  .open {
    display: flex;
    align-items: center;
    gap: 14px;
    width: 100%;
    min-height: 54px;
    padding: 6px 48px 6px 16px;
    border-radius: var(--radius-card);
  }

  .host,
  .grow .small-text {
    display: block;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .when {
    white-space: nowrap;
    font-variant-numeric: tabular-nums;
  }

  .remove {
    position: absolute;
    top: calc(50% - 14px);
    right: 10px;
    display: grid;
    place-items: center;
    width: 28px;
    height: 28px;
    border-radius: var(--radius-control);
    color: var(--text-secondary);
    opacity: 0;
  }

  .entry:hover .remove {
    opacity: 1;
  }

  .remove:hover {
    background: var(--subtle);
  }

  .remove .icon {
    font-size: 10px;
  }
</style>
