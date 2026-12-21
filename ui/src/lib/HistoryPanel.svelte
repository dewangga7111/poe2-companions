<script lang="ts">
  import { history, type HistoryView } from './backend'
  import DayColumns from './DayColumns.svelte'
  import { demoHistory, isDemo } from './demo'

  let range = $state(30)
  let view = $state.raw<HistoryView | null>(null)
  let error = $state<string | null>(null)
  let showTable = $state(false)

  $effect(() => {
    const days = range
    if (isDemo()) {
      view = demoHistory(days)
      return
    }
    history(days)
      .then((v) => (view = v))
      .catch((e) => (error = String(e)))
  })

  const hours = (minutes: number) => (minutes >= 60 ? `${(minutes / 60).toFixed(1)} j` : `${minutes} m`)
  const compact = (n: number) => (n >= 1000 ? `${(n / 1000).toFixed(1)}K` : String(n))
</script>

<section class="card wide">
  <div class="head">
    <h3>Riwayat bermain</h3>
    <div class="controls">
      {#each [14, 30, 90] as r (r)}
        <button class={{ on: range === r }} onclick={() => (range = r)}>{r} hari</button>
      {/each}
    </div>
  </div>

  {#if error}
    <p class="danger">{error}</p>
  {:else if view}
    <div class="tiles">
      <div><span>Waktu aktif</span><b>{hours(view.totals.active_minutes)}</b></div>
      <div><span>Map selesai</span><b>{compact(view.totals.maps)}</b></div>
      <div><span>Waktu di dalam map</span><b>{hours(Math.round(view.totals.map_seconds / 60))}</b></div>
      <div><span>Death</span><b>{compact(view.totals.deaths)}</b></div>
    </div>
    <p class="muted small">
      Total sejak {view.totals.first_day ?? '-'}. Waktu aktif = menit yang ada tulisannya di Client.txt,
      jadi waktu diam lama di game tidak terhitung.
    </p>

    <div class="charts">
      <DayColumns
        title="Waktu aktif per hari (jam)"
        days={view.days}
        value={(d) => d.active_minutes / 60}
        format={(h) => (Number.isInteger(h) ? `${h} j` : `${h.toFixed(1)} j`)}
      />
      <DayColumns title="Map selesai per hari" days={view.days} value={(d) => d.maps} />
      <DayColumns title="Death per hari" days={view.days} value={(d) => d.deaths} />
    </div>

    <button class="link" onclick={() => (showTable = !showTable)}>
      {showTable ? 'Sembunyikan tabel' : 'Lihat sebagai tabel'}
    </button>
    {#if showTable}
      <table>
        <thead>
          <tr><th>Hari</th><th>Waktu aktif</th><th>Map</th><th>Di dalam map</th><th>Death</th><th>Level up</th></tr>
        </thead>
        <tbody>
          {#each [...view.days].reverse() as d (d.day)}
            <tr>
              <td>{d.day}</td>
              <td>{hours(d.active_minutes)}</td>
              <td>{d.maps}</td>
              <td>{hours(Math.round(d.map_seconds / 60))}</td>
              <td>{d.deaths}</td>
              <td>{d.level_ups}</td>
            </tr>
          {/each}
        </tbody>
      </table>
    {/if}
  {/if}
</section>

<style>
  .wide {
    max-width: 1040px;
  }

  .head {
    display: flex;
    justify-content: space-between;
    align-items: center;
  }

  .controls {
    display: flex;
    gap: 4px;
  }

  .controls button {
    padding: 3px 9px;
    font-size: 12px;
  }

  .controls button.on {
    border-color: var(--gold);
    color: var(--gold);
  }

  .tiles {
    display: flex;
    flex-wrap: wrap;
    gap: 28px;
    margin: 10px 0 4px;
  }

  .tiles div {
    display: grid;
  }

  .tiles span {
    font-size: 12px;
    color: var(--muted);
  }

  .tiles b {
    font-size: 22px;
    font-weight: 600;
  }

  .charts {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(260px, 1fr));
    gap: 18px;
    margin: 14px 0 8px;
  }

  table {
    width: 100%;
    margin-top: 8px;
    border-collapse: collapse;
    font-size: 12px;
    font-variant-numeric: tabular-nums;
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

  .danger {
    color: var(--danger);
  }
</style>
