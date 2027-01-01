<script lang="ts">
  import { notice } from './message.svelte';
</script>

<div class="place" role="status">
  {#if notice.text}<div class="notice">{notice.text}</div>{/if}
</div>

<style>
  .place {
    position: fixed;
    z-index: 20;
    right: 0;
    bottom: 44px;
    left: 0;
    display: flex;
    justify-content: center;
    pointer-events: none;
  }

  .notice {
    padding: 8px 16px 10px;
    border: 1px solid var(--flyout-border);
    border-radius: var(--radius-flyout);
    background: var(--flyout);
    box-shadow: 0 8px 16px var(--shadow);
    animation: rise 0.18s var(--ease);
  }

  @keyframes rise {
    from {
      transform: translateY(8px);
      opacity: 0;
    }
  }
</style>
