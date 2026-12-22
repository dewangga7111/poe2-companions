<script lang="ts" module>
  export type ImportResult = { ok: boolean; note: string }
</script>

<script lang="ts">
  import { fetchPobLink } from '../backend'
  import { decodePobCode, isLink, parsePobXml, type PobBuild } from './pob'

  let {
    onimport,
  }: {
    /** Called with the chosen spec's nodes; replaces the current plan when `ok`. */
    onimport: (
      nodes: string[],
      className: string | null,
      attributes: Record<string, 'str' | 'dex' | 'int'>,
    ) => ImportResult
  } = $props()

  let text = $state('')
  let busy = $state(false)
  let error = $state<string | null>(null)
  let done = $state<string | null>(null)
  let build = $state.raw<PobBuild | null>(null)
  let specIndex = $state(0)

  async function read() {
    error = null
    done = null
    build = null
    const input = text.trim()
    if (!input) return
    busy = true
    try {
      const code = isLink(input) ? await fetchPobLink(input) : input
      const b = parsePobXml(await decodePobCode(code))
      build = b
      specIndex = b.activeSpec
      if (b.specs.length === 1) apply()
    } catch (e) {
      error = e instanceof Error ? e.message : String(e)
    } finally {
      busy = false
    }
  }

  function apply() {
    if (!build) return
    const spec = build.specs[specIndex]
    const picks: Record<string, 'str' | 'dex' | 'int'> = {}
    for (const a of ['str', 'dex', 'int'] as const) for (const k of spec.attributes[a]) picks[k] = a
    const res = onimport(spec.nodes, build.className, picks)
    if (!res.ok) error = res.note
    else done = `Rencana diganti: ${build.className ?? 'build'}, "${spec.title}". ${res.note}`
  }
</script>

<div class="import">
  <textarea
    bind:value={text}
    rows="3"
    placeholder="Tempel PoB code, atau link pobb.in / pastebin.com"
    spellcheck="false"
  ></textarea>
  <button onclick={read} disabled={busy || !text.trim()}>{busy ? 'Membaca...' : 'Import'}</button>

  {#if build && build.specs.length > 1}
    <div class="specs">
      <select bind:value={specIndex}>
        {#each build.specs as s, i (i)}
          <option value={i}>{s.title} ({s.nodes.length})</option>
        {/each}
      </select>
      <button onclick={apply}>Pakai tree ini</button>
    </div>
  {/if}

  {#if error}<p class="danger">{error}</p>{/if}
  {#if done}<p class="ok">{done}</p>{/if}
  <p class="muted small">Rencana yang sekarang akan diganti.</p>
</div>

<style>
  .import {
    display: grid;
    gap: 6px;
  }

  textarea,
  select {
    font: inherit;
    font-size: 12px;
    color: var(--text);
    background: var(--panel-2);
    border: 1px solid var(--border);
    border-radius: 4px;
    padding: 6px;
  }

  textarea {
    resize: vertical;
    font-family: ui-monospace, Consolas, monospace;
    word-break: break-all;
  }

  .specs {
    display: flex;
    gap: 6px;
  }

  .specs select {
    flex: 1;
    min-width: 0;
  }

  p {
    margin: 0;
  }

  .danger {
    color: var(--danger);
  }

  .ok {
    color: var(--ok);
  }

  .muted {
    color: var(--muted);
  }

  .small {
    font-size: 12px;
  }
</style>
