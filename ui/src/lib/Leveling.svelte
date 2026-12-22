<script lang="ts">
  import { onDestroy } from 'svelte'
  import { actBests, type ActBest } from './backend'
  import { isDemo } from './demo'
  import { clock, describe, duration, log, parseGameTime } from './logStore.svelte'

  /** Older than this, the area time is history (game closed), not a live timer. */
  const STALE_MS = 6 * 3600 * 1000

  let now = $state(Date.now())
  const timer = setInterval(() => (now = Date.now()), 1000)
  onDestroy(() => clearInterval(timer))

  const status = $derived(log.status)
  const session = $derived(status?.session)
  const feed = $derived(session ? [...session.recent].reverse() : [])
  // The log can list one node more than once (likely weapon set 1 and 2), so group by id.
  const passives = $derived.by(() => {
    const byId = new Map<string, { id: string; name: string; at: string; count: number }>()
    for (const p of session?.passives ?? []) {
      const seen = byId.get(p.id)
      if (seen) {
        seen.count += 1
        seen.at = p.at
      } else byId.set(p.id, { ...p, count: 1 })
    }
    return [...byId.values()].sort((a, b) => b.at.localeCompare(a.at))
  })
  /** Log silent this long = game closed: stop the live act clock at the last line. */
  const LIVE_MS = 10 * 60 * 1000

  const acts = $derived.by(() => {
    if (!session) return []
    const lastSeen = session.last_seen ? parseGameTime(session.last_seen).getTime() : now
    const live = now - lastSeen < LIVE_MS
    return session.acts.map((a) => {
      let ms = a.seconds * 1000
      const stay = session.active_stay
      if (stay && stay.act === a.act) {
        ms += (live ? now : lastSeen) - parseGameTime(stay.since).getTime()
      }
      return { ...a, ms, current: stay?.act === a.act }
    })
  })
  const totalActMs = $derived(acts.reduce((sum, a) => sum + a.ms, 0))

  // personal best per act, refreshed when an act is added
  let bests = $state.raw<Map<number, ActBest>>(new Map())
  $effect(() => {
    void session?.acts.length
    if (isDemo()) {
      bests = new Map([
        [1, { act: 1, seconds: 3300, character: 'Old_Monk' }],
        [2, { act: 2, seconds: 4100, character: 'Old_Monk' }],
      ])
      return
    }
    actBests()
      .then((list) => (bests = new Map(list.map((b) => [b.act, b]))))
      .catch(() => (bests = new Map()))
  })

  /** Signed gap to the best: `+2m 10d` slower, `-45d` faster. */
  function gap(ms: number, best: ActBest) {
    const d = ms - best.seconds * 1000
    return `${d > 0 ? '+' : '-'}${duration(Math.abs(d))}`
  }
  const deaths = $derived(session ? [...session.death_log].reverse() : [])

  const areaAge = $derived(
    session?.area ? now - parseGameTime(session.area.entered_at).getTime() : 0,
  )
</script>

{#if log.error}
  <section class="card"><p class="danger">{log.error}</p></section>
{:else if !status}
  <p class="muted">Memuat...</p>
{:else if !status.path || !status.exists}
  <section class="card">
    <h3>Client.txt tidak ditemukan</h3>
    <p class="muted">
      {status.path ? `File tidak ada: ${status.path}` : 'Lokasi instalasi Path of Exile 2 tidak terdeteksi.'}
      Atur lokasinya di halaman Settings.
    </p>
  </section>
{:else if session}
  <div class="grid">
    <section class="card stat">
      <span class="label">Karakter</span>
      {#if session.character}
        <b>{session.character.name}</b>
        <span>{session.character.class} · level {session.character.level}</span>
      {:else}
        <span class="muted">Belum terdeteksi (tunggu level up)</span>
      {/if}
    </section>

    <section class="card stat">
      <span class="label">Area</span>
      {#if session.area}
        <b>{session.area.name}</b>
        <span>
          {#if session.area.level}Area level {session.area.level} ·{/if}
          {#if areaAge < STALE_MS}
            masuk {clock(session.area.entered_at)} · {duration(areaAge)}
          {:else}
            terakhir {parseGameTime(session.area.entered_at).toLocaleString('id-ID', {
              day: 'numeric',
              month: 'short',
              hour: '2-digit',
              minute: '2-digit',
            })}
          {/if}
        </span>
      {:else}
        <span class="muted">-</span>
      {/if}
    </section>

    <section class="card stat">
      <span class="label">Death sesi ini</span>
      <b class={{ danger: session.deaths > 0 }}>{session.deaths}</b>
      <span class="muted">
        {#if session.afk}AFK ·{/if}
        {session.game_focused === false ? 'game tidak fokus' : session.game_focused ? 'game fokus' : ''}
      </span>
    </section>
  </div>

  <div class="columns">
    <section class="card">
      <h3>Waktu per act</h3>
      {#if acts.length === 0}
        <p class="muted">Belum ada area campaign di log.</p>
      {:else}
        <table>
          <thead>
            <tr><th>Act</th><th>Waktu</th><th>PB</th><th>Level masuk</th><th>Mulai</th></tr>
          </thead>
          <tbody>
            {#each acts as a (a.act)}
              <tr class={{ current: a.current }}>
                <td>Act {a.act}</td>
                <td class="num">{duration(a.ms)}</td>
                <td class="num" title={bests.get(a.act) ? `PB ${duration(bests.get(a.act)!.seconds * 1000)} (${bests.get(a.act)!.character})` : ''}>
                  {#if bests.get(a.act)}
                    <span class={a.ms <= bests.get(a.act)!.seconds * 1000 ? 'ahead' : 'behind'}>
                      {a.ms <= bests.get(a.act)!.seconds * 1000 ? '▲' : '▼'} {gap(a.ms, bests.get(a.act)!)}
                    </span>
                  {:else}<span class="muted">-</span>{/if}
                </td>
                <td class="num">{a.character_level_at_entry ?? '-'}</td>
                <td class="muted">{clock(a.first_entered)}</td>
              </tr>
            {/each}
          </tbody>
          <tfoot>
            <tr><td>Total</td><td class="num">{duration(totalActMs)}</td><td></td><td></td><td></td></tr>
          </tfoot>
        </table>
        <p class="muted small">
          Hanya waktu di dalam game. Hideout dan map tidak dihitung. PB = act tercepat yang sudah
          selesai dari semua karakter (▲ lebih cepat, ▼ lebih lambat).
        </p>
      {/if}
    </section>

    <section class="card">
      <h3>Death log ({deaths.length})</h3>
      {#if deaths.length === 0}
        <p class="muted">Belum ada death di log.</p>
      {:else}
        <ul class="feed short">
          {#each deaths as d, i (i)}
            <li class="death">
              <time>{clock(d.at)}</time>
              <span>
                {d.area ?? 'area tidak diketahui'}
                {#if d.area_level}<span class="muted">(area lvl {d.area_level})</span>{/if}
                {#if d.character_level}<span class="muted">· char lvl {d.character_level}</span>{/if}
              </span>
            </li>
          {/each}
        </ul>
      {/if}
    </section>
  </div>

  <div class="columns">
    <section class="card">
      <h3>Aktivitas</h3>
      {#if feed.length === 0}
        <p class="muted">Belum ada aktivitas.</p>
      {:else}
        <ul class="feed">
          {#each feed as item, i (i)}
            <li class={item.event.type}>
              <time>{clock(item.at)}</time>
              <span>{describe(item.event)}</span>
            </li>
          {/each}
        </ul>
      {/if}
    </section>

    <section class="card">
      <h3>Passive dari log ({session.passives.length})</h3>
      <p class="muted small">Hanya perubahan yang tercatat di log terbaru.</p>
      <ul class="feed">
        {#each passives as p (p.id)}
          <li>
            <time>{clock(p.at)}</time>
            <span>
              {p.name}
              {#if p.count > 1}<b class="count" title="Tercatat lebih dari sekali di log, misalnya di weapon set 1 dan 2">×{p.count}</b>{/if}
              <code>{p.id}</code>
            </span>
          </li>
        {/each}
      </ul>
    </section>
  </div>
{/if}

<style>
  .ahead {
    color: #52d1a0;
  }

  .behind {
    color: var(--danger);
  }

  .grid {
    display: grid;
    grid-template-columns: repeat(3, minmax(0, 1fr));
    gap: 12px;
    margin-bottom: 12px;
  }

  .columns {
    display: grid;
    grid-template-columns: 3fr 2fr;
    gap: 12px;
    align-items: start;
  }

  .card {
    max-width: none;
  }

  .columns + .columns {
    margin-top: 12px;
  }

  table {
    width: 100%;
    border-collapse: collapse;
  }

  th {
    text-align: left;
    color: var(--muted);
    font-weight: 500;
    font-size: 12px;
  }

  th,
  td {
    padding: 4px 6px;
    border-bottom: 1px solid #221d17;
  }

  td.num {
    font-family: var(--mono);
  }

  tr.current td:first-child {
    color: var(--gold);
  }

  tfoot td {
    font-weight: 600;
    border-bottom: none;
  }

  .feed.short {
    max-height: 220px;
  }

  .stat {
    display: flex;
    flex-direction: column;
    gap: 2px;
  }

  .stat b {
    font-size: 18px;
    color: var(--text);
  }

  .label {
    color: var(--muted);
    font-size: 12px;
    text-transform: uppercase;
    letter-spacing: 0.05em;
  }

  .feed {
    list-style: none;
    margin: 0;
    padding: 0;
    max-height: 420px;
    overflow: auto;
  }

  .feed li {
    display: flex;
    gap: 10px;
    padding: 3px 0;
    border-bottom: 1px solid #221d17;
  }

  .feed time {
    color: var(--muted);
    font-family: var(--mono);
    font-size: 12px;
    flex: none;
  }

  .feed li.death span,
  .danger {
    color: var(--danger);
  }

  .feed li.level_up span {
    color: var(--gold);
  }

  .feed li.chat span {
    color: #c39bff;
  }

  .feed li.passive_allocated span {
    color: var(--ok);
  }

  .count {
    color: var(--gold);
    font-size: 12px;
  }

  .muted {
    color: var(--muted);
  }

  .small {
    font-size: 12px;
    margin-top: -4px;
  }
</style>
