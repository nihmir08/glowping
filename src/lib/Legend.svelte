<script lang="ts">
  import { t } from './text.svelte';
</script>

<span class="legend small-text"><i></i>{t.responseTime}<i class="lost"></i>{t.packetLost}</span>

<style>
  .legend {
    display: flex;
    flex: none;
    align-items: center;
    gap: 6px;
  }

  i {
    width: 14px;
    height: 2px;
    background: var(--chart-line);
  }

  .lost {
    width: 2px;
    height: 11px;
    margin-left: 12px;
    background: var(--chart-loss);
  }
</style>
