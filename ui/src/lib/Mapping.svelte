<script lang="ts">
  import { onDestroy } from 'svelte'
  import type { MapRun } from './backend'
  import { clock, duration, log, parseGameTime } from './logStore.svelte'

  let now = $state(Date.now())
  const timer = setInterval(() => (now = Date.now()), 1000)
  onDestroy(() => clearInterval(timer))

  const session = $derived(log.status?.session ?? null)
  const current = $derived(session?.current_map ?? null)
  // a run whose player is inside only counts live time while the log is alive
  const stale = $derived(
    session?.last_seen ? now - parseGameTime(session.last_seen).getTime() > 10 * 60_000 : true,
  )

  function inside(run: MapRun) {
    const live = run.inside_since && !stale ? now - parseGameTime(run.inside_since).getTime() : 0
    return run.seconds * 1000 + Math.max(0, live)
  }

  const runs = $derived([...(session?.maps ?? [])].reverse())

  const stats = $derived.by(() => {
    const all = session?.maps ?? []
    if (all.length === 0) return null
    const total = all.reduce((a, r) => a + r.seconds, 0)
    const sorted = all.map((r) => r.seconds).sort((a, b) => a - b)
    const median = sorted[Math.floor(sorted.length / 2)]
    const deaths = all.reduce((a, r) => a + r.deaths, 0)
    // span from the first start to the last exit, hideout time included
    const span =
      parseGameTime(all[all.length - 1].last_exit).getTime() - parseGameTime(all[0].started_at).getTime()
    return {
      count: all.length,
      median,
      total,
      deaths,
      perHour: span > 0 ? (all.length / span) * 3_600_000 : null,
      share: span > 0 ? (total * 1000) / span : null,
    }
  })

  /** Bar length relative to the slowest run in the list. */
  const longest = $derived(Math.max(1, ...runs.map((r) => r.seconds)))
</script>

<div class="stack">
  <section class="card">
    <h3>Map sekarang</h3>
    {#if current}
      <div class="current">
        <div>
          <div class="name">{current.name}</div>
          <div class="muted">Level area {current.area_level} · mulai {clock(current.started_at)}</div>
        </div>
        <div class="big">{duration(inside(current))}</div>
      </div>
      <p class="muted small">
        {current.inside_since ? 'Di dalam map' : 'Di luar map (hideout / town)'}
        · masuk {current.entries}×
        {#if current.deaths}· <span class="danger">{current.deaths} death</span>{/if}
      </p>
    {:else}
      <p class="muted">Tidak sedang menjalankan map. Run map dibaca dari Client.txt.</p>
    {/if}
  </section>

  {#if stats}
    <section class="card">
      <h3>Ringkasan ({stats.count} map di log)</h3>
      <div class="numbers">
        <div><b>{duration(stats.median * 1000)}</b><span>median waktu</span></div>
        {#if stats.perHour !== null}<div><b>{stats.perHour.toFixed(1)}</b><span>map / jam</span></div>{/if}
        {#if stats.share !== null}<div><b>{Math.round(stats.share * 100)}%</b><span>waktu di dalam map</span></div>{/if}
        <div><b>{stats.deaths}</b><span>death</span></div>
      </div>
      <p class="muted small">
        Map / jam dihitung dari mulai map pertama sampai keluar dari map terakhir, termasuk waktu di
        hideout.
      </p>
    </section>
  {/if}

  <section class="card wide">
    <h3>Riwayat map</h3>
    {#if runs.length === 0}
      <p class="muted">Belum ada map selesai di log.</p>
    {:else}
      <table>
        <thead>
          <tr><th>Mulai</th><th>Map</th><th>Lvl</th><th>Waktu di dalam</th><th>Masuk</th><th>Death</th></tr>
        </thead>
        <tbody>
          {#each runs as r (r.started_at + r.area_id)}
            <tr>
              <td class="muted">{clock(r.started_at)}</td>
              <td>{r.name}</td>
              <td>{r.area_level}</td>
              <td>
                <span class="bar" style:--w="{(r.seconds / longest) * 100}%"></span>
                {duration(r.seconds * 1000)}
              </td>
              <td>{r.entries}</td>
              <td class={{ danger: r.deaths > 0 }}>{r.deaths}</td>
            </tr>
          {/each}
        </tbody>
      </table>
    {/if}
  </section>
</div>

<style>
  .stack {
    display: grid;
    gap: 12px;
  }

  .wide {
    max-width: 760px;
  }

  .current {
    display: flex;
    justify-content: space-between;
    align-items: center;
  }

  .name {
    font-size: 18px;
    color: var(--gold);
  }

  .big {
    font-size: 26px;
    font-variant-numeric: tabular-nums;
  }

  .numbers {
    display: flex;
    flex-wrap: wrap;
    gap: 22px;
    margin: 6px 0;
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

  table {
    width: 100%;
    border-collapse: collapse;
    font-size: 13px;
  }

  th {
    text-align: left;
    font-weight: 500;
    color: var(--muted);
    font-size: 12px;
    padding: 4px 6px;
    border-bottom: 1px solid var(--border);
  }

  td {
    padding: 4px 6px;
    border-bottom: 1px solid #1d1913;
    font-variant-numeric: tabular-nums;
  }

  .bar {
    display: inline-block;
    width: 60px;
    height: 6px;
    margin-right: 6px;
    border-radius: 3px;
    background: linear-gradient(to right, var(--gold) var(--w), #2a241d var(--w));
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
