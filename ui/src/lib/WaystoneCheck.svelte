<script lang="ts" module>
  const KEY = 'poe2c.waystone.avoid'
  /** Examples to start from; every build fears different mods. */
  const DEFAULT_AVOID = ['Cursed with', 'reduced Recovery', 'maximum Player Resistances', 'Regeneration']

  export function loadAvoid(): string[] {
    try {
      const v = JSON.parse(localStorage.getItem(KEY) ?? 'null')
      return Array.isArray(v) ? v : DEFAULT_AVOID
    } catch {
      return DEFAULT_AVOID
    }
  }

  /** Mod lines that contain one of the phrases (case does not matter). */
  export function dangerous(lines: string[], avoid: string[]): string[] {
    const needles = avoid.map((a) => a.trim().toLowerCase()).filter(Boolean)
    return lines.filter((l) => needles.some((n) => l.toLowerCase().includes(n)))
  }
</script>

<script lang="ts">
  import type { Item } from './backend'

  let { item }: { item: Item } = $props()

  let avoid = $state(loadAvoid())
  let editing = $state(false)
  let draft = $state('')

  const lines = $derived(item.mods.flatMap((m) => m.stats.map((s) => s.text)))
  const bad = $derived(dangerous(lines, avoid))

  function edit() {
    draft = avoid.join('\n')
    editing = true
  }

  function save() {
    avoid = draft
      .split('\n')
      .map((l) => l.trim())
      .filter(Boolean)
    localStorage.setItem(KEY, JSON.stringify(avoid))
    editing = false
  }
</script>

<section class="waystone {bad.length ? 'bad' : 'ok'}">
  <div class="head">
    <b>
      {#if item.unidentified}
        Waystone belum diidentifikasi
      {:else if bad.length}
        {bad.length} mod yang kamu hindari
      {:else}
        Aman untuk build kamu
      {/if}
    </b>
    <button class="link" onclick={() => (editing ? save() : edit())}>
      {editing ? 'Simpan' : 'Atur mod yang dihindari'}
    </button>
  </div>
  {#if bad.length && !editing}
    <ul>
      {#each bad as l (l)}<li>{l}</li>{/each}
    </ul>
  {/if}
  {#if editing}
    <textarea bind:value={draft} rows="6" spellcheck="false"></textarea>
    <p class="muted small">Satu potongan teks per baris. Mod yang memuat teks itu ditandai.</p>
  {/if}
</section>

<style>
  .waystone {
    margin-top: 12px;
    padding: 8px 10px;
    border-radius: 4px;
    border: 1px solid var(--border);
  }

  .waystone.ok {
    border-color: #2f6b55;
  }

  .waystone.bad {
    border-color: var(--danger);
  }

  .head {
    display: flex;
    justify-content: space-between;
    gap: 8px;
  }

  .ok b {
    color: #52d1a0;
  }

  .bad b,
  li {
    color: var(--danger);
  }

  ul {
    margin: 6px 0 0;
    padding-left: 18px;
  }

  textarea {
    width: 100%;
    box-sizing: border-box;
    margin-top: 8px;
    font: 12px ui-monospace, Consolas, monospace;
    color: var(--text);
    background: var(--panel-2);
    border: 1px solid var(--border);
    border-radius: 4px;
    padding: 6px;
  }

  .link {
    background: none;
    border: none;
    padding: 0;
    font-size: 12px;
    color: var(--muted);
  }

  .link:hover {
    color: var(--gold);
  }

  .muted {
    color: var(--muted);
  }

  .small {
    font-size: 12px;
  }
</style>
