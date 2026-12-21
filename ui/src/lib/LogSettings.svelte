<script lang="ts">
  import { changeLogPath, log } from './logStore.svelte'

  let input = $state('')
  let busy = $state(false)
  let error = $state<string | null>(null)

  async function save(path: string | null) {
    busy = true
    error = null
    try {
      await changeLogPath(path)
      input = ''
    } catch (e) {
      error = String(e)
    } finally {
      busy = false
    }
  }
</script>

<section class="card">
  <h3>Client.txt</h3>
  <p class="muted">
    Log game dibaca read-only untuk zone, level, death, passive, dan whisper.
  </p>

  {#if log.status}
    <p>
      {#if log.status.path}
        <code>{log.status.path}</code>
        <span class={log.status.exists ? 'ok' : 'danger'}>
          {log.status.exists ? '· ditemukan' : '· file tidak ada'}
        </span>
        <span class="muted">({log.status.auto_detected ? 'otomatis' : 'manual'})</span>
      {:else}
        <span class="danger">Belum ditemukan.</span>
      {/if}
    </p>
    {#if log.status.error}
      <p class="danger">Gagal membaca: {log.status.error}</p>
    {/if}
  {/if}

  <div class="row">
    <input
      bind:value={input}
      placeholder="...\Path of Exile 2\logs\Client.txt"
      disabled={busy}
    />
    <button onclick={() => save(input)} disabled={busy || !input.trim()}>Simpan</button>
    <button onclick={() => save(null)} disabled={busy}>Deteksi otomatis</button>
  </div>
  {#if error}<p class="danger">{error}</p>{/if}
</section>

<style>
  .row {
    display: flex;
    gap: 8px;
  }

  input {
    flex: 1;
    font: inherit;
    color: var(--text);
    background: var(--panel-2);
    border: 1px solid var(--border);
    border-radius: 4px;
    padding: 6px 8px;
  }

  code {
    word-break: break-all;
  }

  .muted {
    color: var(--muted);
  }

  .ok {
    color: var(--ok);
  }

  .danger {
    color: var(--danger);
  }
</style>
