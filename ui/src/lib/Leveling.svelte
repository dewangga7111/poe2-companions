<script lang="ts">
  import { onDestroy } from 'svelte'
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
