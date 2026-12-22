<script lang="ts">
  import { onDestroy, onMount } from 'svelte'
  import { DEMO_PLAN, isDemo } from '../demo'
  import { log } from '../logStore.svelte'
  import { TREE_VERSION, TreeModel, type TreeNode } from './model'
  import PobImport, { type ImportResult } from './PobImport.svelte'
  import { treeCompare } from './compare.svelte'
  import { treePlan } from './planRequest.svelte'
  import { exportPobCode } from './pob'
  import { draw, fitView, loadIcons, pick, toTree, type Attr, type Icons, type View } from './render'

  const STORAGE_KEY = 'poe2c.tree.plan'

  let model = $state.raw<TreeModel | null>(null)
  let icons = $state.raw<Icons | null>(null)
  let loadError = $state<string | null>(null)

  let classIndex = $state(-1)
  let allocated = $state.raw<Set<string>>(new Set())
  let showAscendancy = $state(false)
  /** Chosen ascendancy (`ascendancyId` of its nodes, such as `Duelist1`). */
  let ascendancyId = $state<string | null>(null)
  /** Attribute picked per allocated attribute node. */
  let attributes = $state<Record<string, Attr>>({})
  /** Weapon set (1 or 2) per allocated node that only counts with that set. */
  let weaponSets = $state<Record<string, number>>({})
  /** What the last import from another page did. */
  let planNote = $state<string | null>(null)
  let query = $state('')
  let hover = $state.raw<TreeNode | null>(null)
  let preview = $state.raw<Set<string>>(new Set())
  let view = $state.raw<View | null>(null)
  let tip = $state<{ x: number; y: number } | null>(null)

  let wrap = $state<HTMLDivElement>()!
  let canvas = $state<HTMLCanvasElement>()!

  const start = $derived(model && classIndex >= 0 ? (model.startFor(classIndex) ?? null) : null)
  const matches = $derived(model ? model.search(query) : new Set<string>())
  const isAsc = (k: string) => !!model?.nodes.get(k)?.ascendancyId
  // main-tree points in the order they were planned; the class start is free
  const planned = $derived(new Set([...allocated].filter((k) => k !== start?.key && !isAsc(k))))
  const planOrder = $derived(model ? [...planned].flatMap((k) => model!.nodes.get(k) ?? []) : [])
  const ascPlanned = $derived(
    [...allocated].filter((k) => isAsc(k) && model?.nodes.get(k)?.kind !== 'ascStart').length,
  )
  const ascendancyOptions = $derived(model && classIndex >= 0 ? model.classes[classIndex].ascendancyList : [])
  const attrCounts = $derived.by(() => {
    const c = { str: 0, dex: 0, int: 0, open: 0 }
    for (const k of planned) {
      if (!model?.nodes.get(k)?.isAttribute) continue
      const a = attributes[k]
      if (a) c[a]++
      else c.open++
    }
    return c
  })

  // ---- tracking: passives the game log says were taken, or a set sent from another page ----
  const source = $derived(treeCompare.source)
  const fromLog = $derived.by(() => {
    const keys = new Set<string>()
    if (!model) return keys
    if (source?.keys) {
      for (const k of source.keys) if (model.nodes.has(k)) keys.add(k)
      return keys
    }
    const ids = source?.ids ?? (log.status?.session.passives ?? []).map((p) => p.id)
    for (const id of ids) {
      const n = model.byId.get(id)
      if (n) keys.add(n.key)
    }
    return keys
  })
  const logClass = $derived.by(() => {
    const name = source ? source.className : log.status?.session.character?.class
    return name && model ? (model.classIndexByName(name) ?? null) : null
  })

  // ---- export to Path of Building 2 ----
  let exported = $state<{ what: string; code: string } | null>(null)
  let copied = $state(false)

  async function exportTree(what: 'plan' | 'taken') {
    if (!model) return
    const cls = what === 'plan' ? classIndex : (logClass ?? classIndex)
    const startKey = cls >= 0 ? model.startFor(cls)?.key : undefined
    if (cls < 0 || !startKey) {
      exported = { what, code: '' }
      return
    }
    const keys = what === 'plan' ? [...allocated] : [...fromLog]
    const nodes = [...new Set([startKey, ...keys])]
    const level = what === 'taken' ? (log.status?.session.character?.level ?? null) : null
    const code = await exportPobCode({
      title: what === 'plan' ? 'Rencana PoE2 Companion' : (source?.label ?? 'Dari log'),
      className: model.classes[cls].name,
      classId: cls,
      level: source ? null : level,
      treeVersion: TREE_VERSION,
      nodes,
      ascendancy: what === 'plan' ? (model.ascendancy(ascendancyId) ?? null) : null,
      attributes: what === 'plan' ? attributes : {},
    })
    exported = { what, code }
    copied = false
  }

  async function copyExport() {
    if (!exported?.code) return
    await navigator.clipboard.writeText(exported.code)
    copied = true
  }
  const progress = $derived.by(() => {
    if (!model) return null
    const done = [...planned].filter((k) => fromLog.has(k))
    const offPlan = [...fromLog].filter((k) => !planned.has(k))
    const reached = new Set([...fromLog, ...(start ? [start.key] : [])])
    const next = [...planned].filter(
      (k) => !fromLog.has(k) && [...(model!.nodes.get(k)?.adj ?? [])].some((nb) => reached.has(nb)),
    )
    const node = (k: string) => model!.nodes.get(k)!
    return { done: done.length, offPlan: offPlan.map(node), next: next.map(node) }
  })
  const weaponCounts = $derived.by(() => {
    const c = { 1: 0, 2: 0 } as Record<number, number>
    for (const [k, v] of Object.entries(weaponSets)) if (allocated.has(k) && (v === 1 || v === 2)) c[v]++
    return c
  })
  const summary = $derived(model ? model.statSummary([...allocated].filter((k) => k !== start?.key), attributes) : [])

  // ---- persistence ----
  function save() {
    localStorage.setItem(
      STORAGE_KEY,
      JSON.stringify({
        version: TREE_VERSION,
        classIndex,
        allocated: [...allocated],
        ascendancy: ascendancyId,
        attributes: Object.fromEntries(Object.entries(attributes).filter(([k]) => allocated.has(k))),
        weaponSets: Object.fromEntries(Object.entries(weaponSets).filter(([k]) => allocated.has(k))),
      }),
    )
  }

  function restore(m: TreeModel) {
    try {
      const stored = JSON.parse(localStorage.getItem(STORAGE_KEY) ?? 'null')
      const saved = stored ?? (isDemo() ? DEMO_PLAN : null)
      if (saved?.version !== TREE_VERSION) return
      classIndex = saved.classIndex ?? -1
      allocated = new Set((saved.allocated as string[]).filter((k) => m.nodes.has(k)))
      ascendancyId = saved.ascendancy ?? null
      attributes = saved.attributes ?? {}
      weaponSets = saved.weaponSets ?? {}
    } catch {
      // ignore a broken saved plan
    }
  }

  // ---- actions ----
  function chooseClass(index: number) {
    if (!model) return
    classIndex = index
    const s = model.startFor(index)
    allocated = s ? new Set([s.key]) : new Set()
    ascendancyId = null
    attributes = {}
    weaponSets = {}
    preview = new Set()
    save()
    if (s) centerOn(s, 0.12)
  }

  function reset() {
    allocated = start ? new Set([start.key]) : new Set()
    attributes = {}
    weaponSets = {}
    planNote = null
    if (ascendancyId) chooseAscendancy(ascendancyId)
    save()
  }

  /** Switch ascendancy: drop the old ascendancy's nodes and take the new start. */
  function chooseAscendancy(id: string | null) {
    if (!model) return
    const kept = [...allocated].filter((k) => !isAsc(k))
    const s = id ? model.ascStartFor(id) : undefined
    allocated = new Set(s ? [...kept, s.key] : kept)
    ascendancyId = s ? id : null
    if (s) {
      showAscendancy = true
      fit()
      centerOn(s, 0.12)
    }
    save()
  }

  /** Right click on an allocated attribute node: none, Str, Dex, Int, none ... */
  function cycleAttribute(n: TreeNode) {
    if (!n.isAttribute || !allocated.has(n.key)) return
    const order: (Attr | undefined)[] = [undefined, 'str', 'dex', 'int']
    const next = order[(order.indexOf(attributes[n.key]) + 1) % order.length]
    const copy = { ...attributes }
    if (next) copy[n.key] = next
    else delete copy[n.key]
    attributes = copy
    save()
  }

  /** Keys a click would add, in planned order (nearest first). */
  function pathFor(n: TreeNode): string[] {
    if (!model || !start) return []
    if (n.ascendancyId) {
      return n.ascendancyId === ascendancyId ? model.ascPathTo(allocated, n).reverse() : []
    }
    return model.pathTo(allocated, start, n).reverse()
  }

  function toggle(n: TreeNode) {
    if (!model || !start) return
    if (n.ascendancyId && n.ascendancyId !== ascendancyId) {
      chooseAscendancy(n.ascendancyId)
      return
    }
    if (allocated.has(n.key)) {
      if (n === start || n.kind === 'ascStart') return
      // keep the planned order: filter the old list instead of rebuilding it
      const keep = n.ascendancyId
        ? model.withoutAscNode(allocated, n.key)
        : model.withoutNode(allocated, start, n.key)
      allocated = new Set([...allocated].filter((k) => keep.has(k) || (!n.ascendancyId && isAsc(k))))
    } else {
      const path = pathFor(n)
      if (path.length === 0) return
      allocated = new Set([...allocated, ...path])
    }
    preview = new Set()
    save()
  }

  function importNodes(
    nodes: string[],
    className: string | null,
    picks?: Record<string, Attr>,
    sets?: Record<string, number>,
  ): ImportResult {
    if (!model) return { ok: false, note: 'Data tree belum siap.' }
    const plan = model.planFromNodes(nodes, className)
    const ascNode = nodes.map((k) => model!.nodes.get(k)).find((n) => n?.ascendancyId)
    if (!plan) return { ok: false, note: 'Tidak bisa menentukan class dari build ini.' }
    if (plan.allocated.size <= 1) {
      return { ok: false, note: `Tidak ada node yang cocok dengan tree ${TREE_VERSION}.` }
    }
    classIndex = plan.classIndex
    allocated = plan.allocated
    ascendancyId = ascNode?.ascendancyId ?? null
    if (ascendancyId) {
      const s = model.ascStartFor(ascendancyId)
      if (s) allocated = new Set([...allocated, s.key])
    }
    attributes = picks ?? {}
    weaponSets = sets ?? {}
    planNote = null
    preview = new Set()
    save()
    fit()
    const skipped = plan.unknown ? ` ${plan.unknown} node tidak dikenal (beda versi tree?) dilewati.` : ''
    return { ok: true, note: `${plan.allocated.size - 1} node dimuat.${skipped}` }
  }

  function centerOn(n: TreeNode, scale?: number) {
    if (!view) return
    const s = scale ?? view.scale
    view = { ...view, scale: s, ox: view.width / 2 - n.x * s, oy: view.height / 2 - n.y * s }
  }

  function fit() {
    if (!model || !view) return
    view = fitView(model, { showAscendancy }, view.width, view.height, view.dpr)
  }

  // a plan sent from another page (build guide)
  $effect(() => {
    const req = treePlan.request
    const m = model
    if (!req || !m || !view) return
    treePlan.request = null
    const keys: string[] = []
    const sets: Record<string, number> = {}
    let missing = 0
    for (const id of req.ids) {
      const n = m.byId.get(id)
      if (!n) {
        missing++
        continue
      }
      keys.push(n.key)
      if (req.weaponSets[id]) sets[n.key] = req.weaponSets[id]
    }
    const res = importNodes(keys, req.className, {}, sets)
    if (res.ok && req.ascendancy && req.ascendancy !== ascendancyId) chooseAscendancy(req.ascendancy)
    const skipped = missing ? ` ${missing} node tidak dikenal dilewati.` : ''
    planNote = res.ok ? `Dari "${req.label}": ${res.note}${skipped}` : res.note
  })

  // ---- canvas plumbing ----
  $effect(() => {
    // redraw whenever anything drawn changes; Svelte batches these updates already
    const state = { allocated, preview, matches, fromLog, hover, showAscendancy, attributes, weaponSets, icons }
    const v = view
    const m = model
    if (!m || !v || !canvas) return
    const ctx = canvas.getContext('2d')
    if (ctx) draw(ctx, m, v, state)
  })

  let observer: ResizeObserver | null = null
  function resize() {
    const rect = wrap.getBoundingClientRect()
    const dpr = window.devicePixelRatio || 1
    canvas.width = Math.round(rect.width * dpr)
    canvas.height = Math.round(rect.height * dpr)
    canvas.style.width = `${rect.width}px`
    canvas.style.height = `${rect.height}px`
    if (!view && model) view = fitView(model, { showAscendancy }, rect.width, rect.height, dpr)
    else if (view) view = { ...view, width: rect.width, height: rect.height, dpr }
  }

  let drag: { x: number; y: number; ox: number; oy: number; moved: boolean } | null = null

  function onPointerDown(e: PointerEvent) {
    if (!view) return
    canvas.setPointerCapture(e.pointerId)
    drag = { x: e.clientX, y: e.clientY, ox: view.ox, oy: view.oy, moved: false }
  }

  function localPoint(e: MouseEvent): [number, number] {
    const r = canvas.getBoundingClientRect()
    return [e.clientX - r.left, e.clientY - r.top]
  }

  function onPointerMove(e: PointerEvent) {
    if (!model || !view) return
    if (drag) {
      const dx = e.clientX - drag.x
      const dy = e.clientY - drag.y
      if (Math.abs(dx) + Math.abs(dy) > 3) drag.moved = true
      if (drag.moved) {
        view = { ...view, ox: drag.ox + dx, oy: drag.oy + dy }
        tip = null
        return
      }
    }
    const [x, y] = localPoint(e)
    const n = pick(model, view, { showAscendancy }, x, y)
    if (n !== hover) {
      hover = n
      preview = n ? new Set(pathFor(n)) : new Set()
    }
    tip = n ? { x, y } : null
  }

  function onPointerUp(e: PointerEvent) {
    if (e.button === 0 && drag && !drag.moved && hover) toggle(hover)
    drag = null
    canvas.releasePointerCapture(e.pointerId)
  }

  function onWheel(e: WheelEvent) {
    if (!view) return
    e.preventDefault()
    const [x, y] = localPoint(e)
    const [tx, ty] = toTree(view, x, y)
    const scale = Math.min(1.2, Math.max(0.008, view.scale * Math.exp(-e.deltaY * 0.0015)))
    view = { ...view, scale, ox: x - tx * scale, oy: y - ty * scale }
  }

  onMount(async () => {
    try {
      // icons arrive later; the tree draws without them meanwhile
      loadIcons(TREE_VERSION).then((i) => (icons = i))
      const m = await TreeModel.load()
      restore(m)
      model = m
      observer = new ResizeObserver(resize)
      observer.observe(wrap)
      // `?zoom=0.4` opens zoomed in on the class start (dev aid for previews)
      const zoom = Number(new URLSearchParams(location.search).get('zoom'))
      if (zoom > 0 && start) {
        resize()
        centerOn(start, zoom)
      }
    } catch (e) {
      loadError = String(e)
    }
  })

  onDestroy(() => {
    observer?.disconnect()
  })

  function kindLabel(n: TreeNode) {
    if (n.ascendancyId) return 'Ascendancy'
    if (n.isAttribute) return 'Attribute'
    return {
      normal: 'Passive',
      notable: 'Notable',
      keystone: 'Keystone',
      jewel: 'Jewel socket',
      mastery: 'Mastery',
      start: 'Class start',
      ascStart: 'Ascendancy',
    }[n.kind]
  }
</script>

{#if loadError}
  <section class="card"><p class="danger">Gagal memuat data tree: {loadError}</p></section>
{:else}
  <div class="layout">
    <div class="main">
      <div class="bar">
        <select value={classIndex} onchange={(e) => chooseClass(+e.currentTarget.value)}>
          <option value={-1}>— Pilih class —</option>
          {#each model?.classes ?? [] as c (c.index)}
            <option value={c.index}>{c.name}</option>
          {/each}
        </select>
        {#if ascendancyOptions.length}
          <select value={ascendancyId ?? ''} onchange={(e) => chooseAscendancy(e.currentTarget.value || null)}>
            <option value="">— Ascendancy —</option>
            {#each ascendancyOptions as a (a.id)}<option value={a.id}>{a.name}</option>{/each}
          </select>
        {/if}
        {#if logClass !== null && logClass !== classIndex}
          <button onclick={() => chooseClass(logClass!)}>
            Pakai class dari log ({model?.classes[logClass].name})
          </button>
        {/if}
        <input bind:value={query} placeholder="Cari node / stat..." />
        {#if query.trim().length >= 2}<span class="muted">{matches.size} cocok</span>{/if}
        <label class="muted">
          <input type="checkbox" bind:checked={showAscendancy} onchange={fit} /> Ascendancy
        </label>
        <button onclick={fit}>Fit</button>
        <button onclick={reset} disabled={!start}>Reset</button>
      </div>

      <div class="canvas" bind:this={wrap}>
        <canvas
          bind:this={canvas}
          onpointerdown={onPointerDown}
          onpointermove={onPointerMove}
          onpointerup={onPointerUp}
          oncontextmenu={(e) => {
            e.preventDefault()
            if (hover) cycleAttribute(hover)
          }}
          onpointerleave={() => {
            hover = null
            preview = new Set()
            tip = null
          }}
          onwheel={onWheel}
        ></canvas>
        {#if !model}<p class="loading muted">Memuat data tree {TREE_VERSION}...</p>{/if}
        {#if tip && hover}
          <div class="tip" style:left="{tip.x + 16}px" style:top="{tip.y + 16}px">
            <div class="name">{hover.kind === 'start' ? model?.startLabel(hover) : hover.name}</div>
            <div class="kind">{kindLabel(hover)}</div>
            {#if hover.isAttribute}
              <div class="stats">
                {attributes[hover.key]
                  ? `+5 ${{ str: 'Strength', dex: 'Dexterity', int: 'Intelligence' }[attributes[hover.key]]}`
                  : '+5 Strength / Dexterity / Intelligence (pilih satu)'}
              </div>
              {#if allocated.has(hover.key)}<div class="hint">Klik kanan: ganti atribut</div>{/if}
            {:else if hover.stats.length}
              <div class="stats">{hover.stats.join('\n')}</div>
            {/if}
            {#if hover.flavour}<div class="flavour">{hover.flavour}</div>{/if}
            {#if fromLog.has(hover.key)}<div class="logged">Sudah diambil (log)</div>{/if}
            {#if preview.size}
              <div class="hint">Klik: +{preview.size} poin</div>
            {:else if allocated.has(hover.key) && hover !== start}
              <div class="hint">Klik: lepas node</div>
            {/if}
          </div>
        {/if}
      </div>
    </div>

    <aside>
      <section>
        <h3>Rencana</h3>
        {#if start}
          <p>
            <b class="gold">{planned.size}</b> poin · {model?.classes[classIndex]?.name}
            {#if ascendancyId}
              · {model?.ascendancy(ascendancyId)?.name} <b class={{ gold: ascPlanned <= 8, over: ascPlanned > 8 }}>{ascPlanned}/8</b>
            {/if}
          </p>
          {#if attrCounts.str + attrCounts.dex + attrCounts.int + attrCounts.open}
            <p class="muted small">
              Atribut: +{attrCounts.str * 5} Str, +{attrCounts.dex * 5} Dex, +{attrCounts.int * 5} Int
              {#if attrCounts.open}· {attrCounts.open} node belum dipilih (klik kanan){/if}
            </p>
          {/if}
          {#if weaponCounts[1] + weaponCounts[2]}
            <p class="muted small">
              Weapon set: <span class="set1">●</span> {weaponCounts[1]} node set 1 ·
              <span class="set2">●</span> {weaponCounts[2]} node set 2 (hanya aktif dengan senjata itu)
            </p>
          {/if}
          {#if planNote}<p class="ok small">{planNote}</p>{/if}
          {#if planned.size}
            <details>
              <summary class="muted small">Urutan poin ({planned.size})</summary>
              <ol class="order">
                {#each planOrder as n (n.key)}
                  <li class={{ done: fromLog.has(n.key) }}>
                    <button class="link" onclick={() => centerOn(n, 0.25)}>
                      {n.isAttribute && attributes[n.key] ? `${n.name} (${attributes[n.key]})` : n.name}
                    </button>
                  </li>
                {/each}
              </ol>
              <p class="muted small">Urutan klik saat menyusun rencana. Yang sudah diambil (log) dicoret.</p>
            </details>
          {/if}
        {:else}
          <p class="muted">Pilih class, lalu klik node untuk menyusun rencana.</p>
        {/if}
      </section>

      <section>
        <h3>Import dari Path of Building</h3>
        <PobImport onimport={importNodes} />
      </section>
      <section>
        <h3>Export ke Path of Building 2</h3>
        <div class="buttons">
          <button onclick={() => exportTree('plan')} disabled={!start}>Rencana</button>
          <button onclick={() => exportTree('taken')} disabled={fromLog.size === 0}>
            {source ? 'Yang ditandai' : 'Dari log'}
          </button>
        </div>
        {#if exported}
          {#if exported.code}
            <textarea readonly rows="3" value={exported.code}></textarea>
            <button class="link" onclick={copyExport}>{copied ? 'Tersalin' : 'Salin code'}</button>
            <p class="muted small">Hanya passive tree (tanpa ascendancy, gear, gem). Import di PoB2 lewat Import/Export Build.</p>
          {:else}
            <p class="muted small">Pilih class dulu.</p>
          {/if}
        {/if}
      </section>

      <section>
        <h3>{source ? 'Progress karakter' : 'Progress karakter (log)'}</h3>
        {#if source}
          <p class="source">
            Menampilkan <b>{source.label}</b>.
            <button class="link" onclick={() => (treeCompare.source = null)}>Kembali ke log</button>
          </p>
        {/if}
        {#if fromLog.size === 0}
          <p class="muted">Belum ada passive tercatat di log.</p>
        {:else if progress}
          <p>
            <span class="logdot"></span>{fromLog.size} node tercatat diambil.
            {#if planned.size}Sesuai rencana: <b>{progress.done}/{planned.size}</b>{/if}
          </p>
          {#if planned.size && progress.next.length}
            <h4>Bisa diambil berikutnya</h4>
            <ul>
              {#each progress.next.slice(0, 8) as n (n.key)}
                <li><button class="link" onclick={() => centerOn(n, 0.25)}>{n.name}</button></li>
              {/each}
            </ul>
          {/if}
          {#if planned.size && progress.offPlan.length}
            <h4>Di luar rencana ({progress.offPlan.length})</h4>
            <ul>
              {#each progress.offPlan.slice(0, 8) as n (n.key)}
                <li><button class="link" onclick={() => centerOn(n, 0.25)}>{n.name}</button></li>
              {/each}
            </ul>
          {/if}
          <p class="muted small">Log hanya mencatat perubahan sejak log terbaru, jadi daftar ini bisa belum lengkap.</p>
        {/if}
      </section>

      <section>
        <h3>Ringkasan stat rencana</h3>
        {#if summary.length === 0}
          <p class="muted">-</p>
        {:else}
          <ul class="stats-list">
            {#each summary as s (s.text)}
              <li>{#if s.count > 1}<b>{s.count}×</b> {/if}{s.text}</li>
            {/each}
          </ul>
        {/if}
      </section>
    </aside>
  </div>
{/if}

<style>
  .ok {
    color: var(--ok);
  }

  .set1 {
    color: #e0894a;
  }

  .set2 {
    color: #8fa3ff;
  }

  .order {
    max-height: 220px;
    overflow: auto;
    margin: 4px 0;
    padding-left: 26px;
    font-size: 12px;
  }

  .order li.done button {
    text-decoration: line-through;
    opacity: 0.6;
  }

  .over {
    color: var(--danger);
  }

  .buttons {
    display: flex;
    gap: 6px;
    margin-bottom: 6px;
  }

  textarea {
    width: 100%;
    box-sizing: border-box;
    font: 11px ui-monospace, Consolas, monospace;
    color: var(--text);
    background: var(--panel-2);
    border: 1px solid var(--border);
    border-radius: 4px;
    word-break: break-all;
  }

  .source {
    padding: 6px 8px;
    border: 1px solid var(--gold);
    border-radius: 4px;
    font-size: 12px;
  }

  .layout {
    display: grid;
    grid-template-columns: 1fr 280px;
    gap: 12px;
    height: calc(100vh - 150px);
    min-height: 420px;
  }

  .main {
    display: flex;
    flex-direction: column;
    min-width: 0;
    border: 1px solid var(--border);
    border-radius: 6px;
    overflow: hidden;
  }

  .bar {
    display: flex;
    flex-wrap: wrap;
    gap: 8px;
    align-items: center;
    padding: 8px;
    background: var(--panel);
    border-bottom: 1px solid var(--border);
  }

  .bar select,
  .bar input:not([type='checkbox']) {
    font: inherit;
    color: var(--text);
    background: var(--panel-2);
    border: 1px solid var(--border);
    border-radius: 4px;
    padding: 4px 8px;
  }

  .bar button {
    padding: 4px 10px;
  }

  .canvas {
    position: relative;
    flex: 1;
    min-height: 0;
  }

  canvas {
    display: block;
    cursor: grab;
    touch-action: none;
  }

  .loading {
    position: absolute;
    inset: 0;
    display: grid;
    place-items: center;
    margin: 0;
  }

  .tip {
    position: absolute;
    pointer-events: none;
    max-width: 340px;
    background: rgba(12, 10, 8, 0.96);
    border: 1px solid var(--gold);
    border-radius: 4px;
    padding: 8px 10px;
    z-index: 2;
  }

  .tip .name {
    color: var(--gold);
    font-weight: 600;
  }

  .tip .kind {
    color: var(--muted);
    font-size: 11px;
    text-transform: uppercase;
    letter-spacing: 0.05em;
  }

  .tip .stats {
    margin-top: 6px;
    color: #8fb8ff;
    white-space: pre-line;
  }

  .tip .flavour {
    margin-top: 6px;
    color: #b58a4c;
    font-style: italic;
  }

  .tip .logged {
    margin-top: 6px;
    color: #52d1a0;
  }

  .tip .hint {
    margin-top: 6px;
    color: var(--ok);
  }

  aside {
    overflow: auto;
    background: var(--panel);
    border: 1px solid var(--border);
    border-radius: 6px;
    padding: 12px;
  }

  aside section + section {
    margin-top: 14px;
    padding-top: 12px;
    border-top: 1px solid #221d17;
  }

  aside h3 {
    font-size: 13px;
  }

  aside h4 {
    margin: 10px 0 4px;
    font-size: 12px;
    color: var(--muted);
    font-weight: 500;
  }

  aside p {
    margin: 4px 0;
  }

  aside ul {
    margin: 0;
    padding-left: 16px;
  }

  .stats-list li {
    margin-bottom: 2px;
  }

  .link {
    background: none;
    border: none;
    padding: 0;
    color: var(--text);
    text-align: left;
  }

  .link:hover {
    color: var(--gold);
  }

  .logdot {
    display: inline-block;
    width: 9px;
    height: 9px;
    margin-right: 6px;
    border: 2px solid #52d1a0;
    border-radius: 50%;
  }

  .gold {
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
