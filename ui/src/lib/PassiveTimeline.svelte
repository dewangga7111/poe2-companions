<script lang="ts">
  import { onMount } from 'svelte'
  import { passiveTimelines, type PassiveTimeline } from './backend'
  import { demoTimelines, isDemo } from './demo'
  import { log } from './logStore.svelte'
  import { nav } from './nav.svelte'
  import { respecs, stepsByLevel } from './timeline'
  import { treeCompare } from './tree/compare.svelte'

  let timelines = $state.raw<PassiveTimeline[]>([])
  let error = $state<string | null>(null)
  let chosen = $state<string | null>(null)
  let stepIndex = $state(-1)

  onMount(async () => {
    try {
      timelines = isDemo() ? demoTimelines() : await passiveTimelines()
    } catch (e) {
      error = String(e)
    }
  })

  const current = $derived(
    timelines.find((t) => t.character === chosen) ??
      timelines.find((t) => t.character === log.status?.session.character?.name) ??
      timelines[0] ??
      null,
  )
  const steps = $derived(current ? stepsByLevel(current.events) : [])
  // the newest step unless the slider moved
  const index = $derived(stepIndex >= 0 && stepIndex < steps.length ? stepIndex : steps.length - 1)
  const step = $derived(steps[index] ?? null)
  const removed = $derived(respecs(steps))

  const levelLabel = (l: number | null) => (l === null ? 'level ?' : `level ${l}`)
  const who = (t: PassiveTimeline) => t.character || '(belum dikenal)'

  function showOnTree() {
    if (!current || !step) return
    treeCompare.source = {
      label: `${who(current)}, ${levelLabel(step.level)}`,
      ids: step.taken,
      className: current.class || null,
    }
    nav.page = 'tree'
  }
</script>

<section class="card wide">
  <h3>Timeline passive (dari log)</h3>
  {#if error}
    <p class="danger">{error}</p>
  {:else if !current}
    <p class="muted">
      Belum ada passive tercatat. Setiap kali kamu ambil atau lepas passive di game, log mencatatnya dan
      app menyimpannya per level.
    </p>
  {:else}
    <div class="row">
      {#if timelines.length > 1}
        <select value={current.character} onchange={(e) => ((chosen = e.currentTarget.value), (stepIndex = -1))}>
          {#each timelines as t (t.character)}
            <option value={t.character}>{who(t)} {t.class ? `(${t.class})` : ''}</option>
          {/each}
        </select>
      {:else}
        <b>{who(current)}</b> <span class="muted">{current.class}</span>
      {/if}
      <span class="muted">{current.events.length} perubahan tercatat</span>
    </div>

    {#if step}
      <div class="slider">
        <input
          type="range"
          min="0"
          max={steps.length - 1}
          value={index}
          oninput={(e) => (stepIndex = +e.currentTarget.value)}
          aria-label="Pilih level"
        />
        <span><b>{levelLabel(step.level)}</b> · {step.taken.length} node</span>
        <button onclick={showOnTree}>Lihat di Skill Tree</button>
      </div>

      <div class="cols">
        <div>
          <h4>Diambil di {levelLabel(step.level)} ({step.gained.length})</h4>
          {#if step.gained.length}
            <ul>{#each step.gained as e (e.at + e.node_id)}<li>{e.name}</li>{/each}</ul>
          {:else}<p class="muted">-</p>{/if}
        </div>
        <div>
          <h4>Dilepas di {levelLabel(step.level)} ({step.lost.length})</h4>
          {#if step.lost.length}
            <ul class="lost">{#each step.lost as e (e.at + e.node_id)}<li>{e.name}</li>{/each}</ul>
          {:else}<p class="muted">-</p>{/if}
        </div>
      </div>
    {/if}

    <h4>Riwayat respec ({removed.length})</h4>
    {#if removed.length === 0}
      <p class="muted">Belum pernah melepas passive.</p>
    {:else}
      <table>
        <thead><tr><th>Waktu</th><th>Level</th><th>Node dilepas</th></tr></thead>
        <tbody>
          {#each removed.slice(0, 30) as e (e.at + e.node_id)}
            <tr><td class="muted">{e.at}</td><td>{e.level ?? '?'}</td><td>{e.name}</td></tr>
          {/each}
        </tbody>
      </table>
    {/if}
    <p class="muted small">
      Log hanya mencatat perubahan. Node yang diambil sebelum app mulai membaca log tidak ada di sini.
    </p>
  {/if}
</section>

<style>
  .wide {
    max-width: 760px;
  }

  .row,
  .slider {
    display: flex;
    align-items: center;
    gap: 10px;
    flex-wrap: wrap;
  }

  .slider {
    margin: 12px 0 4px;
  }

  .slider input {
    flex: 1;
    min-width: 200px;
    accent-color: var(--gold);
  }

  .cols {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 16px;
  }

  h4 {
    margin: 12px 0 4px;
    font-size: 12px;
    font-weight: 500;
    color: var(--muted);
  }

  ul {
    margin: 0;
    padding-left: 18px;
    font-size: 13px;
  }

  .lost li {
    color: var(--danger);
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
    padding: 3px 6px;
  }

  td {
    padding: 3px 6px;
    border-bottom: 1px solid #1d1913;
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
