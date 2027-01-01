<script lang="ts">
  import { t } from './text.svelte';

  interface Props {
    value?: string;
    large?: boolean;
    placeholder?: string;
    onenter: () => void;
  }
  let { value = $bindable(''), large = false, placeholder, onenter }: Props = $props();

  let input: HTMLInputElement;

  export function focus() {
    input.focus();
    input.select();
  }

  function onkeydown(event: KeyboardEvent) {
    if (event.key === 'Enter') onenter();
  }
</script>

<label class={['field', large && 'large']}>
  <span class="icon" aria-hidden="true">&#xE774;</span>
  <input bind:this={input} bind:value {onkeydown} aria-label={t.target} placeholder={placeholder ?? t.example} spellcheck="false" autocomplete="off" autocapitalize="off" />
  {#if value}
    <button class="clear" tabindex="-1" aria-hidden="true" onclick={() => ((value = ''), input.focus())}><span class="icon small">&#xE8BB;</span></button>
  {/if}
</label>

<style>
  .field {
    position: relative;
    display: flex;
    flex: 0 1 360px;
    min-width: 120px;
    align-items: center;
    gap: 10px;
    height: 32px;
    padding: 0 4px 0 10px;
    border: 1px solid var(--control-border);
    border-bottom-color: var(--field-underline);
    border-radius: var(--radius-control);
    background: var(--field);
    background-clip: padding-box;
    cursor: text;
  }

  .field.large {
    flex: 1;
    height: 36px;
  }

  .field:hover:not(:focus-within) {
    background: var(--control-hover);
  }

  .field:focus-within {
    background: var(--field-focus);
  }

  .field:focus-within::after {
    position: absolute;
    right: -1px;
    bottom: -1px;
    left: -1px;
    height: 2px;
    border-radius: 0 0 var(--radius-control) var(--radius-control);
    background: var(--accent);
    content: '';
  }

  .icon {
    color: var(--text-secondary);
  }

  input {
    flex: 1;
    min-width: 0;
    height: 100%;
    border: 0;
    outline: 0;
    background: none;
    user-select: text;
  }

  input::placeholder {
    color: var(--text-secondary);
  }

  .clear {
    display: grid;
    visibility: hidden;
    place-items: center;
    width: 28px;
    height: 24px;
    border-radius: var(--radius-control);
  }

  .field:focus-within .clear {
    visibility: visible;
  }

  .clear:hover {
    background: var(--subtle);
  }

  .clear .icon {
    font-size: 10px;
  }
</style>
