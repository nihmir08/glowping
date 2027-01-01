<script lang="ts">
  let { checked, label, onchange }: { checked: boolean; label: string; onchange: (on: boolean) => void } = $props();
</script>

<button role="switch" aria-checked={checked} aria-label={label} onclick={() => onchange(!checked)}><span></span></button>

<style>
  button {
    flex: none;
    width: 40px;
    height: 20px;
    border: 1px solid var(--field-underline);
    border-radius: 10px;
    background: var(--subtle);
  }

  span {
    display: block;
    width: 12px;
    height: 12px;
    margin-left: 3px;
    border-radius: 6px;
    background: var(--text-secondary);
    transition: margin 0.12s var(--ease);
  }

  button:hover span {
    transform: scale(1.15);
  }

  [aria-checked='true'] {
    border-color: transparent;
    background: var(--accent);
  }

  [aria-checked='true'] span {
    margin-left: 23px;
    background: var(--on-accent);
  }
</style>
