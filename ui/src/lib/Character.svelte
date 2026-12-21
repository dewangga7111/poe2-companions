<script lang="ts">
  import AccountPanel from './AccountPanel.svelte'
  import PassiveTimeline from './PassiveTimeline.svelte'
</script>

<div class="stack">
  <PassiveTimeline />
  <AccountPanel />
</div>

<style>
  .stack {
    display: grid;
    gap: 12px;
  }
</style>
