<script lang="ts">
  import { onMount } from 'svelte'
  import { craftBases, craftPool, type Affix, type CraftBase, type CraftFamily, type Item } from './backend'
  import { addChance, affixLimit, chaosChance, eligible, percent, withinTries, type CraftState, type Target } from './craft'
  import demoCraft from './demo-craft.json'
  import { isDemo } from './demo'
  import { items } from './itemStore.svelte'
  import { craftRequest } from './craftRequest.svelte'

  let bases = $state.raw<CraftBase[]>([])
  let baseName = $state('')
  let pool = $state.raw<CraftFamily[]>([])
  let loading = $state(false)
  let error = $state<string | null>(null)

  let ilvl = $state(82)
  let rarity = $state<CraftState['rarity']>('rare')
  let minModLevel = $state(0)
  let present = $state<Record<string, boolean>>({})
  let targets = $state<Record<string, number>>({})
  let note = $state<string | null>(null)

  onMount(async () => {
    if (isDemo()) {
      bases = demoCraft.bases
      baseName = demoCraft.base
      pool = demoCraft.pool as CraftFamily[]
      present = { IncreasedLife: true, FireResistance: true }
      targets = { ColdResistance: 3, LightningResistance: 3 }
      return
    }
    try {
      loading = true
      bases = await craftBases()
    } catch (e) {
      error = String(e)
    } finally {
      loading = false
    }
  })

  async function loadPool(name: string) {
    if (!name || isDemo()) return
    error = null
    try {
      pool = await craftPool(name)
      present = {}
      targets = {}
    } catch (e) {
      pool = []
      error = String(e)
    }
  }

  const item = $derived<CraftState>({
    ilvl,
    rarity,
    minModLevel,
    present: pool.filter((f) => present[f.group]).map((f) => ({ group: f.group, affix: f.affix })),
  })
  const targetList = $derived<Target[]>(
    Object.entries(targets)
      .filter(([g]) => !present[g])
      .map(([group, maxTier]) => ({ group, maxTier })),
  )
  const options = $derived(eligible(pool, item))
  const desecrated = $derived(pool.filter((f) => f.source === 'desecrated'))
  const total = $derived(options.reduce((a, o) => a + o.tier.weight, 0))
  const add = $derived(targetList.length ? addChance(pool, item, targetList) : null)
  const chaos = $derived(targetList.length ? chaosChance(pool, item, targetList) : null)
  const count = (a: Affix) => item.present.filter((p) => p.affix === a).length

  /** Chance that the next added modifier is this family, any tier. */
  function familyChance(f: CraftFamily) {
    if (total === 0) return 0
    return options.filter((o) => o.family === f).reduce((a, o) => a + o.tier.weight, 0) / total
  }

  const rollable = (f: CraftFamily) => f.tiers.filter((t) => t.level <= ilvl)
  const label = (f: CraftFamily) => (rollable(f)[0] ?? f.tiers[f.tiers.length - 1]).text

  function toggleTarget(f: CraftFamily) {
    const next = { ...targets }
    if (f.group in next) delete next[f.group]
    else next[f.group] = rollable(f).length ? rollable(f)[0].tier + Math.min(2, rollable(f).length - 1) : 1
    targets = next
  }

  /** `+(10-19) to maximum Life` and `+15 to maximum Life` both become `+# to maximum Life`. */
  const template = (s: string) => s.replace(/\((-?[\d.]+)-(-?[\d.]+)\)/g, '#').replace(/\d+(\.\d+)?/g, '#')

  // a base sent from another page (build guide gear)
  $effect(() => {
    const wanted = craftRequest.base
    if (!wanted || bases.length === 0) return
    craftRequest.base = null
    const w = wanted.toLowerCase()
    const base = bases.find((b) => b.name.toLowerCase() === w) ?? bases.find((b) => w.endsWith(b.name.toLowerCase()))
    if (!base) {
      note = `Base "${wanted}" tidak ada di data crafting (mungkin unique atau nama umum).`
      return
    }
    note = null
    baseName = base.name
    loadPool(base.name)
  })

  /** Fill base, item level and present mods from the last item copied in game. */
  async function useCopied(copied: Item) {
    const base = bases.find((b) => b.name === copied.base) ?? bases.find((b) => copied.base.endsWith(b.name))
    if (!base) {
      note = `Base "${copied.base}" tidak ada di data crafting.`
      return
    }
    baseName = base.name
    await loadPool(base.name)
    if (copied.item_level) ilvl = copied.item_level
    rarity = copied.rarity === 'magic' ? 'magic' : 'rare'
    const found: Record<string, boolean> = {}
    let unmatched = 0
    for (const m of copied.mods.filter((m) => m.kind === 'prefix' || m.kind === 'suffix' || m.kind === 'explicit')) {
      const f =
        pool.find((f) => m.name && f.tiers.some((t) => t.name === m.name) && (m.kind === 'explicit' || f.affix === m.kind)) ??
        pool.find((f) => f.tiers.some((t) => template(t.text) === m.stats.map((s) => s.template).join('\n')))
      if (f) found[f.group] = true
      else unmatched++
    }
    present = found
    targets = {}
    note = unmatched ? `${unmatched} mod tidak dikenali (desecrated, essence, atau rune tidak dihitung).` : null
  }
</script>

<div class="stack">
  <section class="card">
    <div class="bar">
      <label>
        Base
        <input
          list="craft-bases"
          bind:value={baseName}
          onchange={() => loadPool(baseName)}
          placeholder={loading ? 'Mengunduh data...' : 'contoh: Ruby Ring'}
        />
        <datalist id="craft-bases">
          {#each bases as b (b.name)}<option value={b.name}>{b.item_class}</option>{/each}
        </datalist>
      </label>
      <label>Item level <input type="number" min="1" max="100" bind:value={ilvl} /></label>
      <label>
        Rarity
        <select bind:value={rarity}>
          <option value="magic">Magic (1 prefix + 1 suffix)</option>
          <option value="rare">Rare (3 prefix + 3 suffix)</option>
        </select>
      </label>
      <label title="Greater dan Perfect orb punya level modifier minimum">
        Level mod minimum <input type="number" min="0" max="100" bind:value={minModLevel} />
      </label>
      {#if items.last && !isDemo()}
        <button onclick={() => useCopied(items.last!.item)}>Pakai item yang di-copy ({items.last.item.base})</button>
      {/if}
    </div>
    {#if error}<p class="danger">{error}</p>{/if}
    {#if note}<p class="muted small">{note}</p>{/if}
  </section>

  {#if pool.length}
    <section class="card result">
      <h3>Peluang</h3>
      {#if targetList.length === 0}
        <p class="muted">Tandai mod target di tabel (kolom Target) untuk menghitung peluang.</p>
      {:else}
        <div class="numbers">
          <div>
            <b>{percent(add ?? 0)}</b><span>tambah 1 mod (Exalted, Regal, Augmentation)</span>
          </div>
          <div><b>{percent(chaos ?? 0)}</b><span>Chaos Orb (buang 1, tambah 1)</span></div>
          {#if add}
            <div><b>{Math.ceil(1 / add)}×</b><span>rata-rata percobaan tambah mod</span></div>
            <div><b>{percent(withinTries(add, 10))}</b><span>kena dalam 10 percobaan</span></div>
          {/if}
        </div>
        <p class="muted small">
          Target: {targetList.map((t) => `${t.group} (T${t.maxTier} atau lebih baik)`).join(', ')}.
        </p>
      {/if}
      <p class="warn small">
        Perkiraan. Data game PoE2 tidak memuat bobot asli mod, jadi setiap tier yang bisa muncul dihitung
        sama. Di game, tier tinggi biasanya jauh lebih jarang. Pakai angka ini untuk membandingkan pilihan,
        bukan sebagai peluang pasti.
      </p>
    </section>

    <div class="cols">
      {#each ['prefix', 'suffix'] as const as affix (affix)}
        <section class="card">
          <h3>
            {affix === 'prefix' ? 'Prefix' : 'Suffix'}
            <span class="muted small">{count(affix)}/{affixLimit(rarity)} terisi</span>
          </h3>
          <table>
            <thead>
              <tr><th title="Sudah ada di item">Ada</th><th>Mod (tier terbaik di ilvl ini)</th><th>Tier</th><th>Berikutnya</th><th>Target</th></tr>
            </thead>
            <tbody>
              {#each pool.filter((f) => f.affix === affix && f.source !== 'desecrated') as f (f.group)}
                <tr class={{ off: rollable(f).length === 0, has: present[f.group] }}>
                  <td><input type="checkbox" bind:checked={present[f.group]} aria-label="Sudah ada" /></td>
                  <td>
                    <div class="text">{label(f)}</div>
                    <div class="muted tiny">{f.group}</div>
                  </td>
                  <td class="num muted" title={f.tiers.map((t) => `T${t.tier} ${t.name}: ilvl ${t.level}`).join('\n')}>
                    {rollable(f).length}/{f.tiers.length}
                  </td>
                  <td class="num">{present[f.group] ? '-' : percent(familyChance(f))}</td>
                  <td>
                    {#if !present[f.group] && rollable(f).length}
                      <input type="checkbox" checked={f.group in targets} onchange={() => toggleTarget(f)} aria-label="Target" />
                      {#if f.group in targets}
                        <select bind:value={targets[f.group]} aria-label="Tier minimum">
                          {#each rollable(f) as t (t.id)}<option value={t.tier}>T{t.tier}+</option>{/each}
                        </select>
                      {/if}
                    {/if}
                  </td>
                </tr>
              {/each}
            </tbody>
          </table>
        </section>
      {/each}
    </div>
    {#if desecrated.length}
      <section class="card">
        <h3>Desecrated <span class="muted small">{desecrated.length} mod · dari Abyssal bone, tidak ikut hitungan peluang</span></h3>
        <table>
          <thead><tr><th>Ada</th><th>Mod</th><th>Affix</th><th>ilvl min</th></tr></thead>
          <tbody>
            {#each desecrated as f (f.group)}
              <tr class={{ off: rollable(f).length === 0, has: present[f.group] }}>
                <td><input type="checkbox" bind:checked={present[f.group]} aria-label="Sudah ada" /></td>
                <td><div class="text">{label(f)}</div><div class="muted tiny">{f.tiers[0].name}</div></td>
                <td class="muted">{f.affix === 'prefix' ? 'Prefix' : 'Suffix'}</td>
                <td class="num muted">{Math.min(...f.tiers.map((t) => t.level))}</td>
              </tr>
            {/each}
          </tbody>
        </table>
        <p class="muted small">Mod desecrated yang sudah ada tetap memakai slot prefix atau suffix.</p>
      </section>
    {/if}
    <p class="muted small">Data mod: RePoE (repoe-fork.github.io/poe2), diunduh sekali seminggu. Arahkan kursor ke kolom Tier untuk melihat semua tier.</p>
  {/if}
</div>

<style>
  .stack {
    display: grid;
    gap: 12px;
  }

  .bar {
    display: flex;
    flex-wrap: wrap;
    align-items: end;
    gap: 10px;
  }

  label {
    display: grid;
    gap: 3px;
    font-size: 12px;
    color: var(--muted);
  }

  label input[type='number'] {
    width: 80px;
  }

  .cols {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(420px, 1fr));
    gap: 12px;
  }

  .numbers {
    display: flex;
    flex-wrap: wrap;
    gap: 26px;
    margin: 6px 0;
  }

  .numbers div {
    display: grid;
    max-width: 180px;
  }

  .numbers b {
    font-size: 22px;
    font-weight: 600;
  }

  .numbers span {
    font-size: 12px;
    color: var(--muted);
  }

  .warn {
    color: #d9a441;
  }

  table {
    width: 100%;
    border-collapse: collapse;
    font-size: 12px;
  }

  th {
    text-align: left;
    font-weight: 500;
    color: var(--muted);
    border-bottom: 1px solid var(--border);
    padding: 3px 5px;
  }

  td {
    padding: 3px 5px;
    border-bottom: 1px solid #1d1913;
    vertical-align: top;
  }

  tr.off {
    opacity: 0.4;
  }

  tr.has .text {
    color: var(--gold);
  }

  .text {
    white-space: pre-line;
  }

  .num {
    font-variant-numeric: tabular-nums;
    white-space: nowrap;
  }

  td select {
    font-size: 11px;
    padding: 0 2px;
  }

  .muted {
    color: var(--muted);
  }

  .small {
    font-size: 12px;
  }

  .tiny {
    font-size: 10px;
  }

  .danger {
    color: var(--danger);
  }
</style>
