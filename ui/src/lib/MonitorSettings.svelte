<script lang="ts">
  import { onMount } from 'svelte'
  import {
    listMonitors,
    moveToMonitor,
    setCloseToTray,
    setStartMonitor,
    windowSettings,
    type Monitor,
    type WindowSettings,
  } from './backend'

  let monitors = $state<Monitor[]>([])
  let settings = $state<WindowSettings | null>(null)
  let error = $state<string | null>(null)

  // "Windows" names monitors like \\.\DISPLAY3; show just the last part.
  const label = (name: string) => name.replace(/^\\\\\.\\/, '')

  async function refresh() {
    try {
      ;[monitors, settings] = await Promise.all([listMonitors(), windowSettings()])
      error = null
    } catch (e) {
      error = String(e)
    }
  }

  async function move(name: string) {
    await moveToMonitor(name)
    // the window position changes asynchronously; give it a moment before re-reading
    setTimeout(refresh, 300)
  }

  async function toggleTray(event: Event) {
    await setCloseToTray((event.target as HTMLInputElement).checked)
    await refresh()
  }

  async function chooseStart(event: Event) {
    const value = (event.target as HTMLSelectElement).value
    await setStartMonitor(value === '' ? null : value)
    await refresh()
  }

  onMount(refresh)
</script>

<section class="card">
  <h3>Monitor</h3>
  <p class="muted">
    App dibuka tanpa mengambil fokus dari game. Posisi terakhir window diingat.
  </p>

  {#if error}
    <p class="danger">{error}</p>
  {/if}

  {#if settings}
    <label class="row">
      <span>Buka di</span>
      <select value={settings.start_monitor ?? ''} onchange={chooseStart}>
        <option value="">
          Otomatis{settings.auto_monitor ? ` (${label(settings.auto_monitor)})` : ''}
        </option>
        {#each monitors as m (m.name)}
          <option value={m.name}>{label(m.name)}{m.primary ? ' — utama' : ''}</option>
        {/each}
      </select>
    </label>
  {/if}

  {#if settings}
    <label class="row">
      <input type="checkbox" checked={settings.close_to_tray} onchange={toggleTray} />
      <span>Tombol close menyembunyikan app ke tray (keluar lewat menu tray)</span>
    </label>
  {/if}

  <ul class="monitors">
    {#each monitors as m (m.name)}
      <li class={{ current: m.current }}>
        <div>
          <b>{label(m.name)}</b>
          <span class="muted">
            {m.rect.width}×{m.rect.height}
            {#if m.scale !== 1}@ {Math.round(m.scale * 100)}%{/if}
            {#if m.primary}· utama{/if}
          </span>
        </div>
        {#if m.current}
          <span class="here">Window di sini</span>
        {:else}
          <button onclick={() => move(m.name)}>Pindah ke sini</button>
        {/if}
      </li>
    {/each}
  </ul>
</section>

<style>
  .row {
    display: flex;
    gap: 8px;
    align-items: center;
    margin: 12px 0;
  }

  select {
    font: inherit;
    color: var(--text);
    background: var(--panel-2);
    border: 1px solid var(--border);
    border-radius: 4px;
    padding: 5px 8px;
  }

  .monitors {
    list-style: none;
    margin: 0;
    padding: 0;
    display: grid;
    gap: 6px;
  }

  .monitors li {
    display: flex;
    justify-content: space-between;
    align-items: center;
    padding: 8px 10px;
    border: 1px solid var(--border);
    border-radius: 4px;
    background: var(--panel-2);
  }

  .monitors li.current {
    border-color: var(--gold);
  }

  .here {
    color: var(--gold);
    font-size: 12px;
  }

  .muted {
    color: var(--muted);
  }

  .danger {
    color: var(--danger);
  }
</style>
