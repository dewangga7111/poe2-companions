<script lang="ts">
  import { onMount } from 'svelte'
  import { appInfo, type AppInfo } from './lib/backend'
  import MonitorSettings from './lib/MonitorSettings.svelte'
  import LogSettings from './lib/LogSettings.svelte'
  import Leveling from './lib/Leveling.svelte'
  import Trade from './lib/Trade.svelte'
  import NotifySettings from './lib/NotifySettings.svelte'
  import HotkeySettings from './lib/HotkeySettings.svelte'
  import SkillTree from './lib/tree/SkillTree.svelte'
  import { startItemStore } from './lib/itemStore.svelte'
  import { startLogStore } from './lib/logStore.svelte'
  import HistoryPanel from './lib/HistoryPanel.svelte'
  import Mapping from './lib/Mapping.svelte'
  import PriceCheck from './lib/PriceCheck.svelte'
  import Character from './lib/Character.svelte'
  import Crafting from './lib/Crafting.svelte'
  import BuildGuide from './lib/BuildGuide.svelte'
  import { nav } from './lib/nav.svelte'

  type Page = { id: string; label: string; phase: number; blurb: string }

  const pages: Page[] = [
    { id: 'dashboard', label: 'Dashboard', phase: 0, blurb: 'Riwayat bermain dan status app.' },
    { id: 'leveling', label: 'Leveling', phase: 1, blurb: 'Karakter, area, waktu per act, death, dan passive dari Client.txt.' },
    { id: 'trade', label: 'Trade', phase: 1, blurb: 'Whisper dan permintaan trade dari Client.txt.' },
    { id: 'tree', label: 'Skill Tree', phase: 2, blurb: 'Planner passive tree, ditandai dengan passive yang tercatat di log.' },
    { id: 'build', label: 'Build Guide', phase: 7, blurb: 'Build dari file .build: skill + support, gear target per level, dan passive tree.' },
    { id: 'price', label: 'Price Check', phase: 3, blurb: 'Item yang di-copy di game (Ctrl+C): mod, tier, DPS.' },
    { id: 'mapping', label: 'Mapping', phase: 4, blurb: 'Run map dari Client.txt: waktu di dalam map, portal, death.' },
    { id: 'character', label: 'Karakter', phase: 5, blurb: 'Timeline passive per level dari log, dan karakter dari akun PoE (OAuth).' },
    { id: 'craft', label: 'Crafting', phase: 6, blurb: 'Mod pool per base dan perkiraan peluang currency.' },
    { id: 'settings', label: 'Settings', phase: 1, blurb: 'Monitor, lokasi Client.txt, hotkey, notifikasi.' },
  ]

  let info = $state<AppInfo | null>(null)
  let error = $state<string | null>(null)

  const current = $derived(pages.find((p) => p.id === nav.page)!)

  onMount(async () => {
    startLogStore()
    // an item copied in game opens Price Check (the window is not brought forward)
    startItemStore(() => (nav.page = 'price'))
    try {
      info = await appInfo()
      if (info.start_page && pages.some((p) => p.id === info!.start_page)) nav.page = info.start_page
    } catch (e) {
      error = String(e)
    }
  })
</script>

<div class="shell">
  <nav>
    <div class="brand">PoE2 Companion</div>
    {#each pages as page (page.id)}
      <button class={{ active: page.id === nav.page }} onclick={() => (nav.page = page.id)}>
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

    {#if nav.page === 'dashboard'}
      <HistoryPanel />
      <section class="card status">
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
    {:else if nav.page === 'leveling'}
      <Leveling />
    {:else if nav.page === 'trade'}
      <Trade />
    {:else if nav.page === 'tree'}
      <SkillTree />
    {:else if nav.page === 'price'}
      <PriceCheck />
    {:else if nav.page === 'mapping'}
      <Mapping />
    {:else if nav.page === 'character'}
      <Character />
    {:else if nav.page === 'build'}
      <BuildGuide />
    {:else if nav.page === 'craft'}
      <Crafting />
    {:else if nav.page === 'settings'}
      <div class="stack">
        <MonitorSettings />
        <HotkeySettings />
        <LogSettings />
        <NotifySettings />
      </div>
    {:else}
      <section class="card">
        <p class="muted">Belum dibuat. Dijadwalkan di Fase {current.phase} (lihat <code>plan.md</code>).</p>
      </section>
    {/if}
  </main>
</div>

<style>
  .status {
    margin-top: 12px;
  }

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

  .stack {
    display: grid;
    gap: 12px;
  }

  .muted {
    color: var(--muted);
  }

  .danger {
    color: var(--danger);
  }
</style>
