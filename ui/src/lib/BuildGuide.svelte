<script lang="ts">
  import { onMount } from 'svelte'
  import { baseIcons, buildDelete, buildImport, buildOpenLink, buildsList, gemInfo, type GemInfo } from './backend'
  import { activeAt, gemFallback, parseGuide, slotLabel, sortGear, type Guide, type LevelRange } from './buildguide'
  import { craftRequest } from './craftRequest.svelte'
  import { isDemo } from './demo'
  import demoBuild from './demo-build.json'
  import demoArt from './demo-build-art.json'
  import { log } from './logStore.svelte'
  import { nav } from './nav.svelte'
  import { TREE_VERSION, TreeModel, type TreeNode } from './tree/model'
  import { iconCss, loadIcons, type Icons } from './tree/render'
  import { treePlan } from './tree/planRequest.svelte'

  let guides = $state.raw<Guide[]>([])
  let selected = $state('')
  let gems = $state<Record<string, GemInfo>>({})
  let baseArt = $state<Record<string, string>>({})
  let icons = $state.raw<Icons | null>(null)
  let namesNote = $state<string | null>(null)
  let model = $state.raw<TreeModel | null>(null)
  let error = $state<string | null>(null)
  let note = $state<string | null>(null)
  let busy = $state(false)
  let confirmDelete = $state(false)
  /** Empty shows everything; a number shows what the guide uses at that level. */
  let levelText = $state('')
  let levelTouched = false

  const guide = $derived(guides.find((g) => g.file === selected) ?? guides[0] ?? null)
  const charLevel = $derived(log.status?.session.character?.level ?? null)
  const level = $derived(/^\d+$/.test(levelText.trim()) ? Number(levelText) : null)
  const gem = (id: string) => gems[id]?.name ?? gemFallback(id)
  const gemIcon = (id: string) => gems[id]?.icon ?? null
  const nodeIcon = (n: TreeNode, px: number) => (icons ? iconCss(icons.active, n, px) : null)
  const on = (r: LevelRange) => level === null || activeAt(r, level)
  const rangeText = (r: LevelRange) =>
    r.from <= 1 && r.to >= 100 ? '' : r.to >= 100 ? `lvl ${r.from}+` : `lvl ${r.from}–${r.to}`

  // follow the character's level from the log until the field is edited
  $effect(() => {
    if (!levelTouched && charLevel) levelText = String(charLevel)
  })

  type Taken = TreeNode & { weaponSet: number }
  const passives = $derived.by(() => {
    if (!guide || !model) return null
    const taken: Taken[] = []
    let missing = 0
    for (const p of guide.passives) {
      const n = model.byId.get(p.id)
      if (n) taken.push({ ...n, weaponSet: p.weaponSet })
      else missing++
    }
    const asc = taken.filter((n) => n.ascendancyId && n.kind !== 'ascStart')
    const main = taken.filter((n) => !n.ascendancyId)
    return {
      missing,
      ascName: model.ascendancy(guide.ascendancy)?.name ?? guide.ascendancy,
      asc,
      main: main.filter((n) => n.weaponSet === 0).length,
      set1: main.filter((n) => n.weaponSet === 1).length,
      set2: main.filter((n) => n.weaponSet === 2).length,
      keystones: main.filter((n) => n.kind === 'keystone'),
      notables: main.filter((n) => n.kind === 'notable'),
      attributes: main.filter((n) => n.isAttribute).length,
    }
  })

  const gear = $derived(guide ? sortGear(guide.gear) : [])

  async function load(select?: string) {
    error = null
    try {
      const raws = isDemo() ? [demoBuild] : await buildsList()
      guides = raws.map(parseGuide)
      if (select) selected = select
      else if (!guides.some((g) => g.file === selected)) selected = guides[0]?.file ?? ''
      await loadArt()
    } catch (e) {
      error = String(e)
    }
  }

  /** Gem names and art, base art; from the RePoE data the Crafting page also uses. */
  async function loadArt() {
    if (isDemo()) {
      gems = demoArt.gems
      baseArt = demoArt.bases
      return
    }
    const ids = new Set<string>()
    const bases = new Set<string>()
    for (const g of guides) {
      for (const s of g.skills) [s.id, ...s.supports].forEach((i) => ids.add(i))
      for (const x of g.gear) if (x.base) bases.add(x.base)
    }
    const wantGems = [...ids].filter((i) => !(i in gems))
    const wantBases = [...bases].filter((b) => !(b in baseArt))
    if (wantGems.length + wantBases.length === 0) return
    try {
      const [g, b] = await Promise.all([gemInfo(wantGems), baseIcons(wantBases)])
      gems = { ...gems, ...g }
      baseArt = { ...baseArt, ...b }
      namesNote = null
    } catch {
      namesNote = 'Nama gem diambil dari id di file dan icon tidak tampil; data RePoE belum bisa diunduh.'
    }
  }

  async function importFiles(e: Event & { currentTarget: HTMLInputElement }) {
    const files = [...(e.currentTarget.files ?? [])]
    e.currentTarget.value = ''
    if (files.length === 0) return
    busy = true
    error = null
    note = null
    const failed: string[] = []
    let last: string | undefined
    for (const f of files) {
      try {
        const raw = isDemo() ? { ...demoBuild } : await buildImport(await f.text())
        last = raw.file
      } catch (err) {
        failed.push(`${f.name}: ${err}`)
      }
    }
    await load(last)
    busy = false
    const ok = files.length - failed.length
    if (ok) note = `${ok} build diimport.`
    if (failed.length) error = failed.join('\n')
  }

  async function remove() {
    if (!guide) return
    if (!confirmDelete) {
      confirmDelete = true
      return
    }
    confirmDelete = false
    try {
      if (!isDemo()) await buildDelete(guide.file)
      selected = ''
      await load()
    } catch (e) {
      error = String(e)
    }
  }

  async function openLink() {
    if (!guide || isDemo()) return
    try {
      await buildOpenLink(guide.file)
    } catch (e) {
      error = String(e)
    }
  }

  function toTree() {
    if (!guide) return
    treePlan.request = {
      label: guide.name,
      ids: guide.passives.map((p) => p.id),
      className: guide.className,
      ascendancy: guide.ascendancy,
      weaponSets: Object.fromEntries(guide.passives.filter((p) => p.weaponSet).map((p) => [p.id, p.weaponSet])),
    }
    nav.page = 'tree'
  }

  function toCraft(base: string) {
    craftRequest.base = base
    nav.page = 'craft'
  }

  onMount(() => {
    load()
    loadIcons(TREE_VERSION).then((i) => (icons = i))
    TreeModel.load()
      .then((m) => (model = m))
      .catch((e) => (error = `Data tree: ${e}`))
  })
</script>

<div class="page">
  <section class="card top">
    <div class="row">
      <label class="field grow">
        <span>Build</span>
        <select
          value={guide?.file ?? ''}
          onchange={(e) => {
            selected = e.currentTarget.value
            confirmDelete = false
          }}
          disabled={guides.length === 0}
        >
          {#if guides.length === 0}<option value="">Belum ada build</option>{/if}
          {#each guides as g (g.file)}
            <option value={g.file}>{g.name}</option>
          {/each}
        </select>
      </label>
      <label class="field">
        <span>Level</span>
        <input
          class="level"
          type="number"
          min="1"
          max="100"
          placeholder="semua"
          value={levelText}
          oninput={(e) => {
            levelText = e.currentTarget.value
            levelTouched = true
          }}
        />
      </label>
      <label class="file">
        <input type="file" accept=".build,.json" multiple onchange={importFiles} disabled={busy} />
        <span class="btn">{busy ? 'Mengimport...' : 'Import file .build'}</span>
      </label>
      {#if guide}
        <button class={{ danger: confirmDelete }} onclick={remove} onblur={() => (confirmDelete = false)}>
          {confirmDelete ? 'Yakin hapus?' : 'Hapus'}
        </button>
      {/if}
    </div>
    <p class="muted small">
      File <code>.build</code> dari situs build (misalnya Mobalytics). Bisa pilih beberapa file sekaligus; build
      dengan nama sama diganti. Level kosong menampilkan semua.
      {#if charLevel}Level karakter dari log: {charLevel}.{/if}
    </p>
    {#if note}<p class="ok small">{note}</p>{/if}
    {#if error}<p class="danger small pre">{error}</p>{/if}
  </section>

  {#if guide}
    <section class="card head">
      <div>
        <h2>{guide.name}</h2>
        <p class="muted">
          {guide.className ?? 'Class tidak diketahui'}{passives?.ascName ? ` · ${passives.ascName}` : ''}
          {#if guide.author} · oleh {guide.author}{/if}
          {#if guide.link}
            · <button class="link" onclick={openLink} title={guide.link}>buka guide</button>
          {/if}
        </p>
      </div>
      <div class="numbers">
        <div><b>{guide.passives.length}</b><span>passive</span></div>
        <div><b>{guide.skills.length}</b><span>skill</span></div>
        <div><b>{guide.gear.length}</b><span>slot gear</span></div>
      </div>
    </section>

    <div class="grid">
      <section class="card">
        <h3>Skill <span class="muted small">{level !== null ? `dipakai di level ${level}` : 'semua level'}</span></h3>
        {#if guide.skills.length === 0}<p class="muted">Tidak ada skill di file ini.</p>{/if}
        <ul class="skills">
          {#each guide.skills as s, i (i)}
            <li class={{ off: !on(s) }}>
              <div class="gem">
                {#if gemIcon(s.id)}<img class="gem-icon" src={gemIcon(s.id)} alt="" loading="lazy" />{/if}
                <div>
                  <div class="skill">
                    <b>{gem(s.id)}</b>
                    {#if rangeText(s)}<span class="badge">{rangeText(s)}</span>{/if}
                  </div>
                  {#if s.supports.length}
                    <div class="supports">
                      {#each s.supports as sup, j (j)}
                        <span class="chip support">
                          {#if gemIcon(sup)}<img src={gemIcon(sup)} alt="" loading="lazy" />{/if}
                          {gem(sup)}
                        </span>
                      {/each}
                    </div>
                  {/if}
                </div>
              </div>
            </li>
          {/each}
        </ul>
        {#if namesNote}<p class="muted small">{namesNote}</p>{/if}
      </section>

      <section class="card">
        <h3>Passive tree</h3>
        {#if passives}
          <p>
            {passives.main} tree utama
            {#if passives.set1 + passives.set2}
              · <span class="set1">●</span> {passives.set1} weapon set 1 · <span class="set2">●</span>
              {passives.set2} weapon set 2
            {/if}
            · {passives.asc.length} ascendancy
          </p>
          <p class="muted small">
            {passives.attributes} node atribut (file tidak mencatat pilihan Str/Dex/Int-nya).
            {#if passives.missing}{passives.missing} node tidak dikenal di tree ini.{/if}
          </p>
          <button onclick={toTree}>Buka di Skill Tree</button>
          <p class="muted small">Rencana Skill Tree yang sekarang akan diganti.</p>

          {#if passives.asc.length}
            <h4>Ascendancy</h4>
            <div class="chips">
              {#each passives.asc as n (n.key)}
                <span class="chip asc" title={n.stats.join('\n')}>
                  {#if nodeIcon(n, 20)}<span class="nicon" style={nodeIcon(n, 20)}></span>{/if}
                  {n.name}
                </span>
              {/each}
            </div>
          {/if}
          {#if passives.keystones.length}
            <h4>Keystone</h4>
            <div class="chips">
              {#each passives.keystones as n (n.key)}
                <span class="chip key" title={n.stats.join('\n')}>
                  {#if nodeIcon(n, 24)}<span class="nicon" style={nodeIcon(n, 24)}></span>{/if}
                  {n.name}
                </span>
              {/each}
            </div>
          {/if}
          {#if passives.notables.length}
            <h4>Notable ({passives.notables.length})</h4>
            <div class="chips">
              {#each passives.notables as n (n.key)}
                <span class="chip" title={n.stats.join('\n')}>
                  {#if nodeIcon(n, 20)}<span class="nicon" style={nodeIcon(n, 20)}></span>{/if}
                  {#if n.weaponSet}<span class={n.weaponSet === 1 ? 'set1' : 'set2'}>●</span>{/if}
                  {n.name}
                </span>
              {/each}
            </div>
          {/if}
        {:else}
          <p class="muted">Memuat data tree...</p>
        {/if}
      </section>
    </div>

    <section class="card">
      <h3>Gear <span class="muted small">{level !== null ? `dipakai di level ${level}` : 'semua level'}</span></h3>
      {#if gear.length === 0}<p class="muted">Tidak ada gear di file ini.</p>{/if}
      <div class="gear">
        {#each gear as g, i (i)}
          <div class={{ slot: true, off: !on(g) }}>
            <div class="slot-head">
              <span class="muted small">{slotLabel(g.slot)}</span>
              {#if rangeText(g)}<span class="badge">{rangeText(g)}</span>{/if}
            </div>
            <div class="item">
              <div class="art">
                {#if baseArt[g.base]}<img src={baseArt[g.base]} alt="" loading="lazy" />{/if}
              </div>
              <div>
                <div class="base">{g.base || '—'}</div>
                {#if g.mods.length}
                  <ul class="mods">{#each g.mods as m, j (j)}<li>{m}</li>{/each}</ul>
                {/if}
              </div>
            </div>
            {#if g.base}
              <button class="link small" onclick={() => toCraft(g.base)}>Lihat mod pool di Crafting</button>
            {/if}
          </div>
        {/each}
      </div>
      <p class="muted small">Mod adalah target dari guide, bukan nilai pasti. Item yang tidak dipakai di level ini diredupkan.</p>
    </section>
  {:else if !error}
    <section class="card">
      <p class="muted">Belum ada build. Import file <code>.build</code> untuk melihat skill, gear, dan passive-nya.</p>
    </section>
  {/if}
</div>

<style>
  .page {
    display: grid;
    gap: 12px;
    max-width: 1200px;
  }

  .row {
    display: flex;
    gap: 10px;
    align-items: end;
    flex-wrap: wrap;
  }

  .field {
    display: grid;
    gap: 3px;
    font-size: 12px;
    color: var(--muted);
  }

  .grow {
    flex: 1;
    min-width: 260px;
  }

  select,
  input {
    font: inherit;
    font-size: 13px;
    color: var(--text);
    background: var(--panel-2);
    border: 1px solid var(--border);
    border-radius: 4px;
    padding: 4px 6px;
  }

  .level {
    width: 80px;
  }

  .file input {
    display: none;
  }

  .btn {
    display: inline-block;
    padding: 5px 12px;
    border: 1px solid var(--border);
    border-radius: 4px;
    background: var(--panel-2);
    cursor: pointer;
    font-size: 13px;
  }

  .btn:hover {
    border-color: var(--gold);
  }

  .head {
    display: flex;
    justify-content: space-between;
    align-items: center;
    gap: 16px;
  }

  h2 {
    margin: 0 0 4px;
    color: var(--gold);
    font-size: 20px;
  }

  h4 {
    margin: 14px 0 6px;
    font-size: 13px;
    color: var(--muted);
    font-weight: 600;
  }

  .numbers {
    display: flex;
    gap: 22px;
  }

  .numbers div {
    display: grid;
  }

  .numbers b {
    font-size: 22px;
    color: var(--gold);
  }

  .numbers span {
    font-size: 11px;
    color: var(--muted);
    text-transform: uppercase;
  }

  .grid {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(380px, 1fr));
    gap: 12px;
    align-items: start;
  }

  .skills {
    list-style: none;
    margin: 0;
    padding: 0;
    display: grid;
    gap: 8px;
  }

  .skills li {
    padding: 6px 8px;
    background: var(--panel-2);
    border: 1px solid var(--border);
    border-radius: 4px;
  }

  .skill {
    display: flex;
    align-items: center;
    gap: 8px;
  }

  .supports,
  .chips {
    display: flex;
    flex-wrap: wrap;
    gap: 4px;
    margin-top: 4px;
  }

  .chip {
    font-size: 12px;
    padding: 1px 7px;
    border: 1px solid var(--border);
    border-radius: 10px;
    color: var(--text);
  }

  .chip.asc {
    border-color: #7a5aa0;
  }

  .chip.key {
    border-color: var(--danger);
  }

  .badge {
    font-size: 11px;
    color: var(--muted);
    border: 1px solid var(--border);
    border-radius: 3px;
    padding: 0 5px;
  }

  .gear {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(250px, 1fr));
    gap: 8px;
  }

  .slot {
    padding: 8px 10px;
    background: var(--panel-2);
    border: 1px solid var(--border);
    border-radius: 4px;
    display: grid;
    gap: 4px;
    align-content: start;
  }

  .slot-head {
    display: flex;
    justify-content: space-between;
    align-items: center;
  }

  .base {
    color: var(--gold);
    font-weight: 600;
  }

  .mods {
    margin: 0;
    padding-left: 16px;
    font-size: 12px;
    color: #8fb3ff;
  }

  .off {
    opacity: 0.4;
  }

  .gem {
    display: flex;
    gap: 10px;
    align-items: center;
  }

  .gem-icon {
    width: 40px;
    height: 40px;
    object-fit: contain;
    flex: none;
  }

  .chip.support,
  .chip {
    display: inline-flex;
    align-items: center;
    gap: 4px;
  }

  .chip img {
    width: 18px;
    height: 18px;
    object-fit: contain;
    margin-left: -4px;
  }

  .nicon {
    display: inline-block;
    flex: none;
    border-radius: 50%;
    margin-left: -4px;
  }

  .item {
    display: flex;
    gap: 10px;
    align-items: flex-start;
  }

  .art {
    width: 56px;
    height: 72px;
    flex: none;
    display: grid;
    place-items: center;
    background: #0f0d0a;
    border: 1px solid var(--border);
    border-radius: 3px;
  }

  .art img {
    max-width: 52px;
    max-height: 68px;
    object-fit: contain;
  }

  .set1 {
    color: #e0894a;
  }

  .set2 {
    color: #8fa3ff;
  }

  .link {
    background: none;
    border: none;
    padding: 0;
    color: var(--gold);
    cursor: pointer;
    text-decoration: underline;
    justify-self: start;
  }

  p {
    margin: 6px 0;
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

  button.danger {
    border-color: var(--danger);
  }

  .pre {
    white-space: pre-line;
  }
</style>
