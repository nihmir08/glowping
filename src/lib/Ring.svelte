<script lang="ts">
  // Turns while something is being waited for, like the progress ring of Windows.
</script>

<span aria-hidden="true"></span>

<style>
  span {
    flex: none;
    width: 16px;
    height: 16px;
    border: 2px solid var(--divider);
    border-top-color: var(--accent);
    border-radius: 50%;
    animation: turn 0.9s linear infinite;
  }

  @keyframes turn {
    to {
      transform: rotate(1turn);
    }
  }
</style>
