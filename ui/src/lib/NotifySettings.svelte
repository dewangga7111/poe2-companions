<script lang="ts">
  import { onMount } from 'svelte'
  import {
    notifySettings,
    notifyTest,
    setNotifySettings,
    type NotifySettings,
  } from './backend'

  let form = $state<NotifySettings | null>(null)
  let result = $state<{ ok: boolean; text: string } | null>(null)
  let busy = $state(false)

  onMount(async () => {
    form = await notifySettings()
  })

  const clean = (s: NotifySettings): NotifySettings => ({
    ...s,
    discord_webhook: s.discord_webhook?.trim() || null,
    ntfy_url: s.ntfy_url?.trim() || null,
  })

  async function save() {
    if (!form) return
    await setNotifySettings(clean(form))
    result = { ok: true, text: 'Tersimpan.' }
  }

  async function test() {
    if (!form) return
    busy = true
    result = null
    try {
      result = { ok: true, text: await notifyTest(clean(form)) }
    } catch (e) {
      result = { ok: false, text: String(e) }
    } finally {
      busy = false
    }
  }
</script>

<section class="card">
  <h3>Notifikasi ke HP</h3>
  <p class="muted">
    Whisper masuk dikirim ke Discord (webhook channel) atau aplikasi ntfy di HP.
  </p>

  {#if form}
    <label class="check">
      <input type="checkbox" bind:checked={form.enabled} />
      Aktifkan notifikasi whisper
    </label>

    <label class="field">
      <span>Kirim saat</span>
      <select bind:value={form.when}>
        <option value="away_or_unfocused">Game tidak fokus atau AFK</option>
        <option value="afk_only">Hanya saat AFK</option>
        <option value="always">Selalu</option>
      </select>
    </label>

    <label class="field">
      <span>Discord webhook</span>
      <input
        bind:value={form.discord_webhook}
        placeholder="https://discord.com/api/webhooks/..."
      />
    </label>

    <label class="field">
      <span>ntfy topic URL</span>
      <input bind:value={form.ntfy_url} placeholder="https://ntfy.sh/topic-rahasia-kamu" />
    </label>

    <p class="muted small">
      URL webhook dan topic ntfy itu rahasia: siapa pun yang tahu bisa mengirim pesan ke sana.
    </p>

    <div class="row">
      <button onclick={save}>Simpan</button>
      <button onclick={test} disabled={busy}>{busy ? 'Mengirim...' : 'Kirim test'}</button>
    </div>
    {#if result}
      <p class={result.ok ? 'ok' : 'danger'}>{result.text}</p>
    {/if}
  {/if}
</section>

<style>
  .check {
    display: flex;
    gap: 8px;
    align-items: center;
    margin: 10px 0;
  }

  .field {
    display: grid;
    grid-template-columns: 140px 1fr;
    gap: 8px;
    align-items: center;
    margin-bottom: 8px;
  }

  .field span {
    color: var(--muted);
  }

  input:not([type='checkbox']),
  select {
    font: inherit;
    color: var(--text);
    background: var(--panel-2);
    border: 1px solid var(--border);
    border-radius: 4px;
    padding: 6px 8px;
  }

  .row {
    display: flex;
    gap: 8px;
  }

  .muted {
    color: var(--muted);
  }

  .small {
    font-size: 12px;
  }

  .ok {
    color: var(--ok);
  }

  .danger {
    color: var(--danger);
  }
</style>
