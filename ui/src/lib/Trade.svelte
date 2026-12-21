<script lang="ts">
  import { clock, log } from './logStore.svelte'
  import type { Whisper } from './backend'

  const whispers = $derived([...(log.status?.session.whispers ?? [])].reverse())
  const requests = $derived(
    whispers.flatMap((w) => (w.incoming && w.trade ? [{ w, t: w.trade }] : [])),
  )

  let copied = $state<string | null>(null)

  async function copy(text: string) {
    await navigator.clipboard.writeText(text)
    copied = text
    setTimeout(() => {
      if (copied === text) copied = null
    }, 1500)
  }

  const commands = (w: Whisper) => [
    { label: 'Invite', text: `/invite ${w.player}` },
    { label: 'Trade', text: `/tradewith ${w.player}` },
    { label: 'Kick', text: `/kick ${w.player}` },
    { label: 'Balas', text: `@${w.player} ` },
  ]
</script>

<section class="card wide">
  <h3>Permintaan trade ({requests.length})</h3>
  <p class="muted small">
    Tombol menyalin command ke clipboard. Tempel di chat game dengan Enter, Ctrl+V, Enter.
  </p>
  {#if requests.length === 0}
    <p class="muted">Belum ada whisper trade.</p>
  {:else}
    <ul class="requests">
      {#each requests as { w, t }, i (i)}
        <li>
          <div class="head">
            <b class="item">{t.item}</b>
            {#if t.price}<span class="price">{t.price}</span>{/if}
          </div>
          <div class="muted">
            <time>{clock(w.at)}</time>
            · {w.guild ? `<${w.guild}> ` : ''}{w.player}
            {#if t.stash}· tab "{t.stash}"{/if}
            {#if t.left != null && t.top != null}· kiri {t.left}, atas {t.top}{/if}
            {#if t.league}· {t.league}{/if}
          </div>
          {#if t.note}<div class="note">"{t.note}"</div>{/if}
          <div class="actions">
            {#each commands(w) as c (c.label)}
              <button onclick={() => copy(c.text)} title={c.text}>
                {copied === c.text ? 'Tersalin' : c.label}
              </button>
            {/each}
          </div>
        </li>
      {/each}
    </ul>
  {/if}
</section>

<section class="card wide">
  <h3>Semua whisper ({whispers.length})</h3>
  {#if whispers.length === 0}
    <p class="muted">Belum ada whisper di log.</p>
  {:else}
    <ul class="chat">
      {#each whispers as w, i (i)}
        <li class={w.incoming ? 'in' : 'out'}>
          <time>{clock(w.at)}</time>
          <span class="who">{w.incoming ? 'dari' : 'ke'} {w.player}</span>
          <span>{w.message}</span>
        </li>
      {/each}
    </ul>
  {/if}
</section>

<style>
  .wide {
    max-width: none;
    margin-bottom: 12px;
  }

  .requests,
  .chat {
    list-style: none;
    margin: 0;
    padding: 0;
  }

  .requests li {
    padding: 10px 0;
    border-bottom: 1px solid #221d17;
  }

  .head {
    display: flex;
    gap: 10px;
    align-items: baseline;
  }

  .item {
    color: var(--text);
    font-size: 15px;
  }

  .price {
    color: var(--gold);
    font-weight: 600;
  }

  .note {
    margin-top: 4px;
    color: #c39bff;
  }

  .actions {
    display: flex;
    gap: 6px;
    margin-top: 8px;
  }

  .actions button {
    padding: 3px 10px;
    font-size: 12px;
  }

  .chat {
    max-height: 360px;
    overflow: auto;
  }

  .chat li {
    display: flex;
    gap: 10px;
    padding: 3px 0;
  }

  .chat time {
    color: var(--muted);
    font-family: var(--mono);
    font-size: 12px;
    flex: none;
  }

  .who {
    flex: none;
    color: #c39bff;
  }

  .out .who {
    color: var(--muted);
  }

  .muted {
    color: var(--muted);
  }

  .small {
    font-size: 12px;
  }
</style>
