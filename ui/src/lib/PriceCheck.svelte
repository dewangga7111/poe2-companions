<script lang="ts">
  import { parseItemText, type CopiedItem, type Item, type ItemMod, type Stat } from './backend'
  import { items } from './itemStore.svelte'
  import PricePanel from './PricePanel.svelte'
  import WaystoneCheck from './WaystoneCheck.svelte'

  let pasted = $state('')
  let pasteError = $state<string | null>(null)
  let manual = $state.raw<CopiedItem | null>(null)
  let showRaw = $state(false)

  // a newer copy in game replaces a pasted item
  const shown = $derived(manual && (!items.last || manual.at > items.last.at) ? manual : items.last)
  const item = $derived(shown?.item ?? null)

  const KIND_LABEL: Record<ItemMod['kind'], string> = {
    implicit: 'Implicit',
    enchant: 'Enchant',
    rune: 'Rune',
    prefix: 'Prefix',
    suffix: 'Suffix',
    unique: 'Unique',
    explicit: 'Explicit',
    pseudo: 'Total',
  }

  const dps = $derived.by(() => {
    const w = item?.weapon
    if (!w?.attacks_per_second) return null
    let phys = 0
    let ele = 0
    let chaos = 0
    for (const d of w.damage) {
      const v = ((d.min + d.max) / 2) * w.attacks_per_second
      if (d.kind === 'physical') phys += v
      else if (d.kind === 'chaos') chaos += v
      else ele += v
    }
    return { phys, ele, chaos, total: phys + ele + chaos }
  })

  const counts = $derived.by(() => {
    const mods = item?.mods ?? []
    return {
      prefix: mods.filter((m) => m.kind === 'prefix').length,
      suffix: mods.filter((m) => m.kind === 'suffix').length,
    }
  })

  async function parsePasted() {
    pasteError = null
    try {
      const it = await parseItemText(pasted)
      manual = { at: Date.now(), text: pasted, item: it }
      pasted = ''
    } catch (e) {
      pasteError = String(e)
    }
  }

  /** Roll quality 0..1 averaged over ranged values, like poe-item's Stat::roll_quality. */
  function roll(s: Stat): number | null {
    const parts = s.values.flatMap((v, i) => {
      const r = s.ranges[i]
      if (!r) return []
      const [lo, hi] = r[0] <= r[1] ? r : [r[1], r[0]]
      return [hi > lo ? Math.min(1, Math.max(0, (v - lo) / (hi - lo))) : 1]
    })
    return parts.length ? parts.reduce((a, b) => a + b, 0) / parts.length : null
  }

  function rangeText(s: Stat) {
    return s.ranges
      .map((r) => (r ? `${r[0]}–${r[1]}` : null))
      .filter(Boolean)
      .join(', ')
  }

  const tierClass = (t: number | null) => (t === null ? '' : t <= 2 ? 't-top' : t <= 4 ? 't-mid' : 't-low')
  const fmt = (n: number) => (n >= 100 ? n.toFixed(0) : n.toFixed(1))
  const ago = (at: number) => {
    const s = Math.round((Date.now() - at) / 1000)
    return s < 60 ? `${s} dtk lalu` : `${Math.round(s / 60)} mnt lalu`
  }
  const isWeaponOrArmour = (it: Item) =>
    it.weapon !== null || Object.values(it.defences).some((v) => v !== null)
</script>

<div class="grid">
  <section class="card item-card">
    {#if items.error}<p class="danger">{items.error}</p>{/if}

    {#if !item || !shown}
      <p class="muted">
        Belum ada item. Di game, arahkan mouse ke item lalu tekan <kbd>Ctrl</kbd>+<kbd>C</kbd>
        (atau <kbd>Ctrl</kbd>+<kbd>Alt</kbd>+<kbd>C</kbd> untuk melihat tier mod). App membaca
        clipboard otomatis.
      </p>
    {:else}
      <header class="rarity-{item.rarity}">
        {#if item.name}<div class="name">{item.name}</div>{/if}
        <div class="base">{item.base}</div>
        <div class="sub">
          {item.class}
          {#if item.item_level !== null}· ilvl {item.item_level}{/if}
          {#if item.quality}· Q{item.quality}%{/if}
          {#if item.sockets}· socket {item.sockets}{/if}
          {#if item.stack_size}· stack {item.stack_size[0]}/{item.stack_size[1]}{/if}
        </div>
        <div class="flags">
          {#if item.corrupted}<span class="flag bad">Corrupted</span>{/if}
          {#if item.unidentified}<span class="flag">Unidentified</span>{/if}
          {#if item.fractured}<span class="flag">Fractured</span>{/if}
          {#if item.mirrored}<span class="flag">Mirrored</span>{/if}
        </div>
      </header>

      {#if dps}
        <div class="numbers">
          <div><b>{fmt(dps.total)}</b><span>DPS</span></div>
          <div><b>{fmt(dps.phys)}</b><span>pDPS</span></div>
          <div><b>{fmt(dps.ele)}</b><span>eDPS</span></div>
          {#if dps.chaos}<div><b>{fmt(dps.chaos)}</b><span>Chaos</span></div>{/if}
          {#if item.weapon?.crit}<div><b>{item.weapon.crit.toFixed(2)}%</b><span>Crit</span></div>{/if}
          <div><b>{item.weapon?.attacks_per_second?.toFixed(2)}</b><span>APS</span></div>
        </div>
      {:else if isWeaponOrArmour(item)}
        <div class="numbers">
          {#if item.defences.armour}<div><b>{item.defences.armour}</b><span>Armour</span></div>{/if}
          {#if item.defences.evasion}<div><b>{item.defences.evasion}</b><span>Evasion</span></div>{/if}
          {#if item.defences.energy_shield}<div><b>{item.defences.energy_shield}</b><span>ES</span></div>{/if}
          {#if item.defences.block}<div><b>{item.defences.block}%</b><span>Block</span></div>{/if}
        </div>
      {/if}

      {#if item.mods.length}
        <div class="mods">
          {#if item.advanced}
            <p class="muted small">Prefix {counts.prefix}/3 · Suffix {counts.suffix}/3</p>
          {:else if item.rarity === 'rare' || item.rarity === 'magic'}
            <p class="muted small">Tekan Ctrl+Alt+C di game untuk melihat tier dan range roll.</p>
          {/if}
          {#each item.mods as m, i (i)}
            <div class="mod kind-{m.kind}">
              <div class="tag">
                <span class="kind">{KIND_LABEL[m.kind]}</span>
                {#if m.tier !== null}<span class="tier {tierClass(m.tier)}">T{m.tier}</span>{/if}
              </div>
              <div class="lines">
                {#each m.stats as s, j (j)}
                  <div class="line">
                    <span>{s.text}</span>
                    {#if roll(s) !== null}
                      <span class="range" title="Range roll">({rangeText(s)})</span>
                      <span class="roll" style:--q={roll(s)}></span>
                    {/if}
                  </div>
                {/each}
                {#if m.name || m.fractured || m.desecrated}
                  <div class="meta">
                    {#if m.name}"{m.name}"{/if}
                    {#if m.fractured}· fractured{/if}
                    {#if m.desecrated}· desecrated{/if}
                    {#if m.tags.length}· {m.tags.join(', ')}{/if}
                  </div>
                {/if}
              </div>
            </div>
          {/each}
        </div>
      {/if}

      {#if item.waystone_tier !== null}
        <WaystoneCheck {item} />
      {/if}

      <footer>
        <span class="muted small">Dibaca {ago(shown.at)}</span>
        <button class="link" onclick={() => (showRaw = !showRaw)}>
          {showRaw ? 'Sembunyikan' : 'Lihat'} teks asli
        </button>
      </footer>
      {#if showRaw}<pre>{shown.text}</pre>{/if}
    {/if}
  </section>

  <aside>
    {#if item && shown}
      <PricePanel text={shown.text} {item} />
    {/if}

    <section class="card">
      <h3>Tempel teks item</h3>
      <textarea bind:value={pasted} rows="6" placeholder="Item Class: ...&#10;Rarity: ..." spellcheck="false"></textarea>
      <button onclick={parsePasted} disabled={!pasted.trim()}>Baca</button>
      {#if pasteError}<p class="danger">{pasteError}</p>{/if}
    </section>
  </aside>
</div>

<style>
  .grid {
    display: grid;
    grid-template-columns: minmax(0, 700px) 340px;
    gap: 12px;
    align-items: start;
  }

  aside {
    display: grid;
    gap: 12px;
  }

  .item-card {
    max-width: none;
  }

  header {
    text-align: center;
    padding: 10px;
    border-radius: 4px;
    background: var(--panel-2);
    border: 1px solid var(--border);
  }

  .name,
  .base {
    font-size: 17px;
    font-weight: 600;
  }

  .rarity-normal .base {
    color: #c8c8c8;
  }

  .rarity-magic .base {
    color: #8888ff;
  }

  .rarity-rare .name,
  .rarity-rare .base {
    color: #ffff77;
  }

  .rarity-unique .name,
  .rarity-unique .base {
    color: #af6025;
  }

  .rarity-currency .base {
    color: #aa9e82;
  }

  .rarity-gem .base {
    color: #1ba29b;
  }

  .sub {
    color: var(--muted);
    font-size: 12px;
    margin-top: 4px;
  }

  .flags {
    display: flex;
    gap: 6px;
    justify-content: center;
    margin-top: 6px;
  }

  .flag {
    font-size: 11px;
    padding: 1px 6px;
    border: 1px solid var(--border);
    border-radius: 3px;
  }

  .flag.bad {
    color: var(--danger);
    border-color: var(--danger);
  }

  .numbers {
    display: flex;
    flex-wrap: wrap;
    gap: 18px;
    margin: 14px 2px;
  }

  .numbers div {
    display: grid;
  }

  .numbers b {
    font-size: 20px;
    color: var(--gold);
  }

  .numbers span {
    font-size: 11px;
    color: var(--muted);
    text-transform: uppercase;
  }

  .mods {
    display: grid;
    gap: 6px;
    margin-top: 12px;
  }

  .mod {
    display: grid;
    grid-template-columns: 92px 1fr;
    gap: 8px;
    padding: 6px 8px;
    border-radius: 4px;
    background: var(--panel-2);
  }

  .tag {
    display: flex;
    gap: 6px;
    align-items: baseline;
  }

  .kind {
    font-size: 11px;
    color: var(--muted);
    text-transform: uppercase;
  }

  .tier {
    font-size: 12px;
    font-weight: 700;
  }

  .t-top {
    color: #52d1a0;
  }

  .t-mid {
    color: var(--gold);
  }

  .t-low {
    color: var(--muted);
  }

  .lines {
    color: #8fb8ff;
  }

  .kind-implicit .lines,
  .kind-enchant .lines,
  .kind-rune .lines {
    color: #b4b4ff;
  }

  .line {
    display: flex;
    gap: 6px;
    align-items: center;
    flex-wrap: wrap;
  }

  .range {
    color: var(--muted);
    font-size: 12px;
  }

  .roll {
    width: 40px;
    height: 4px;
    border-radius: 2px;
    background: linear-gradient(
      to right,
      #52d1a0 calc(var(--q) * 100%),
      #2a241d calc(var(--q) * 100%)
    );
  }

  .meta {
    font-size: 11px;
    color: var(--muted);
  }

  footer {
    display: flex;
    justify-content: space-between;
    margin-top: 12px;
  }

  pre {
    max-height: 260px;
    overflow: auto;
    padding: 8px;
    font-size: 12px;
    background: var(--panel-2);
    border-radius: 4px;
  }

  textarea {
    width: 100%;
    box-sizing: border-box;
    margin-bottom: 6px;
    font: 12px ui-monospace, Consolas, monospace;
    color: var(--text);
    background: var(--panel-2);
    border: 1px solid var(--border);
    border-radius: 4px;
    padding: 6px;
    resize: vertical;
  }

  kbd {
    padding: 0 4px;
    border: 1px solid var(--border);
    border-radius: 3px;
    font-size: 12px;
  }

  .link {
    background: none;
    border: none;
    padding: 0;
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

  .danger {
    color: var(--danger);
  }
</style>
