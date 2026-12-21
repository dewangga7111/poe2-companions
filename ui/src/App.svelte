<script lang="ts">
  import { onMount } from 'svelte'
  import { appInfo, type AppInfo } from './lib/backend'

  type Page = { id: string; label: string; phase: number; blurb: string }

  const pages: Page[] = [
    { id: 'dashboard', label: 'Dashboard', phase: 0, blurb: 'Ringkasan sesi dan status app.' },
    { id: 'leveling', label: 'Leveling', phase: 1, blurb: 'Zone tracker, act timer, death log dari Client.txt.' },
    { id: 'trade', label: 'Trade', phase: 1, blurb: 'Whisper masuk dan notifikasi ke HP.' },
    { id: 'tree', label: 'Skill Tree', phase: 2, blurb: 'Passive tree viewer dan planner.' },
    { id: 'price', label: 'Price Check', phase: 3, blurb: 'Price check item dari clipboard.' },
    { id: 'mapping', label: 'Mapping', phase: 4, blurb: 'Map tracker dan profit per jam.' },
    { id: 'character', label: 'Karakter', phase: 5, blurb: 'OAuth, gear, dan tracking skill per level.' },
    { id: 'settings', label: 'Settings', phase: 1, blurb: 'Lokasi Client.txt, hotkey, notifikasi.' },
  ]

  let active = $state('dashboard')
  let info = $state<AppInfo | null>(null)
  let error = $state<string | null>(null)

  const current = $derived(pages.find((p) => p.id === active)!)

  onMount(async () => {
    try {
      info = await appInfo()
    } catch (e) {
      error = String(e)
    }
  })
</script>

<div class="shell">
  <nav>
    <div class="brand">PoE2 Companion</div>
    {#each pages as page (page.id)}
      <button class={{ active: page.id === active }} onclick={() => (active = page.id)}>
        {page.label}
      </button>
    {/each}
    <div class="version">
      {#if info}v{info.version}{/if}
    </div>
  </nav>

  <main>
    <h1>{current.label}</h1>
    <p class="muted">{current.blurb}</p>

    {#if active === 'dashboard'}
      <section class="card">
        <h3>Status backend</h3>
        {#if info}
          <p>Tersambung ke Rust backend.</p>
          <ul>
            <li>Versi: <code>{info.version}</code></li>
            <li>OS: <code>{info.os}</code> / <code>{info.arch}</code></li>
            <li>Build: <code>{info.debug ? 'debug' : 'release'}</code></li>
          </ul>
        {:else if error}
          <p class="danger">Backend tidak tersedia: {error}</p>
          <p class="muted">Jalankan lewat <code>npm run tauri dev</code>, bukan browser biasa.</p>
        {:else}
          <p class="muted">Menghubungi backend...</p>
        {/if}
      </section>
    {:else}
      <section class="card">
        <p class="muted">Belum dibuat. Dijadwalkan di Fase {current.phase} (lihat <code>plan.md</code>).</p>
      </section>
    {/if}
  </main>
</div>

<style>
  .shell {
    display: grid;
    grid-template-columns: 200px 1fr;
    height: 100%;
  }

  nav {
    display: flex;
    flex-direction: column;
    gap: 4px;
    padding: 12px;
    background: var(--panel);
    border-right: 1px solid var(--border);
  }

  nav button {
    text-align: left;
    background: transparent;
    border-color: transparent;
  }

  nav button.active {
    background: var(--panel-2);
    border-color: var(--border);
    color: var(--gold);
  }

  .brand {
    font-weight: 700;
    color: var(--gold);
    padding: 4px 10px 12px;
  }

  .version {
    margin-top: auto;
    padding: 0 10px;
    color: var(--muted);
    font-size: 12px;
  }

  main {
    padding: 24px 32px;
    overflow: auto;
  }

  .card {
    background: var(--panel);
    border: 1px solid var(--border);
    border-radius: 6px;
    padding: 16px;
    max-width: 640px;
  }

  .muted {
    color: var(--muted);
  }

  .danger {
    color: var(--danger);
  }
</style>
