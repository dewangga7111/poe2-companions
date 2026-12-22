<script lang="ts">
  import { onMount } from 'svelte'
  import {
    currencyPrice,
    isExchangeItem,
    priceQuery,
    priceSearch,
    setTradeLeague,
    tradeLeagues,
    tradeSettings,
    type Item,
    type CurrencyResult,
    type ItemQuery,
    type League,
    type PriceResult,
  } from './backend'
  import { demoCurrency, demoQuery, demoResult, isDemo } from './demo'

  let { text, item }: { text: string; item: Item } = $props()

  const AUTO_KEY = 'poe2c.price.auto'

  let leagues = $state<League[]>([])
  let league = $state('')
  let auto = $state(localStorage.getItem(AUTO_KEY) !== 'false')
  let query = $state<ItemQuery | null>(null)
  let result = $state.raw<PriceResult | null>(null)
  /** Stackable items (currency, runes, essences ...) go to the bulk exchange instead. */
  let mode = $state<'search' | 'exchange' | null>(null)
  let have = $state<string | null>(null)
  let exchange = $state.raw<CurrencyResult | null>(null)
  let busy = $state(false)
  let error = $state<string | null>(null)
  let copied = $state<string | null>(null)

  onMount(async () => {
    if (isDemo()) {
      leagues = [{ id: 'Demo League', text: 'Demo League' }]
      league = 'Demo League'
      return
    }
    try {
      const [ls, s] = await Promise.all([tradeLeagues(), tradeSettings()])
      leagues = ls
      league = s.league && ls.some((l) => l.id === s.league) ? s.league : (ls[0]?.id ?? '')
      // the item may have arrived before the league list
      if (auto && mode && !result && !exchange) search()
    } catch (e) {
      error = String(e)
    }
  })

  // a new item text gives a new default query, and searches right away when enabled
  $effect(() => {
    const t = text
    const stackable = item.stack_size !== null || item.rarity === 'currency'
    result = null
    exchange = null
    error = null
    query = null
    mode = null
    have = null
    if (isDemo()) {
      if (stackable) {
        mode = 'exchange'
        exchange = demoCurrency()
      } else {
        mode = 'search'
        query = demoQuery()
        result = demoResult()
      }
      return
    }
    const ready = async () => {
      if (stackable && (await isExchangeItem(t))) return 'exchange' as const
      if (item.rarity === 'currency') throw new Error('Item ini tidak ada di bulk exchange.')
      query = await priceQuery(t)
      return 'search' as const
    }
    ready()
      .then((m) => {
        if (t !== text) return
        mode = m
        if (auto && league) search()
      })
      .catch((e) => (error = String(e)))
  })

  async function search() {
    if (!league || busy || !mode || (mode === 'search' && !query)) return
    busy = true
    error = null
    try {
      if (mode === 'exchange') exchange = await currencyPrice(league, text, have)
      else result = await priceSearch(league, $state.snapshot(query)!)
    } catch (e) {
      error = String(e)
    } finally {
      busy = false
    }
  }

  function chooseLeague(id: string) {
    league = id
    setTradeLeague(id).catch(() => {})
  }

  function toggleAuto() {
    auto = !auto
    localStorage.setItem(AUTO_KEY, String(auto))
  }

  async function copy(value: string, key: string) {
    await navigator.clipboard.writeText(value)
    copied = key
    setTimeout(() => (copied = copied === key ? null : copied), 1500)
  }

  const fmtNum = (n: number) =>
    n >= 100 ? Math.round(n).toString() : n >= 1 ? String(Math.round(n * 100) / 100) : n.toPrecision(3)

  function age(iso: string | null) {
    if (!iso) return ''
    const m = Math.round((Date.now() - Date.parse(iso)) / 60_000)
    if (m < 60) return `${m} mnt`
    if (m < 48 * 60) return `${Math.round(m / 60)} jam`
    return `${Math.round(m / 1440)} hari`
  }

  const KIND: Record<string, string> = {
    implicit: 'Imp',
    enchant: 'Ench',
    rune: 'Rune',
    prefix: 'Pre',
    suffix: 'Suf',
    unique: 'Uniq',
    explicit: 'Exp',
    pseudo: 'Total',
  }
</script>

<section class="card">
  <h3>Harga</h3>

  <div class="row">
    <select value={league} onchange={(e) => chooseLeague(e.currentTarget.value)}>
      {#each leagues as l (l.id)}<option value={l.id}>{l.text}</option>{/each}
    </select>
    <label class="muted small"><input type="checkbox" checked={auto} onchange={toggleAuto} /> otomatis</label>
  </div>

  {#if mode === 'exchange'}
    <p class="what">Bulk exchange · dibayar dengan
      <select bind:value={have} onchange={() => (exchange = null)}>
        <option value={null}>otomatis</option>
        <option value="exalted">Exalted Orb</option>
        <option value="divine">Divine Orb</option>
        <option value="chaos">Chaos Orb</option>
      </select>
    </p>
  {/if}

  {#if mode === 'search' && query}
    <p class="what">
      {#if query.name}<b>{query.name}</b>{/if}
      {query.base ?? 'semua base'}
      {#if query.corrupted}<span class="muted">· corrupted</span>{/if}
    </p>

    <ul class="filters">
      {#each query.filters as f, i (i)}
        <li class={{ off: !f.enabled, unknown: !f.id }}>
          <input
            type="checkbox"
            bind:checked={f.enabled}
            disabled={!f.id}
            title={f.id ? '' : 'Stat ini tidak dikenali trade site'}
          />
          <span class="kind">{KIND[f.kind]}</span>
          <span class="text">{f.text}</span>
          {#if f.value !== null}
            <input class="min" type="number" step="any" bind:value={f.min} disabled={!f.enabled} title="Minimum" />
          {/if}
        </li>
      {/each}
    </ul>
    <div class="extra">
      <label class="muted small">
        <input
          type="checkbox"
          checked={query.item_level !== null}
          onchange={(e) => (query!.item_level = e.currentTarget.checked ? (item.item_level ?? 1) : null)}
        />
        Item level min
      </label>
      {#if query.item_level !== null}
        <input class="min" type="number" min="1" max="100" bind:value={query.item_level} />
      {/if}
      <label class="muted small">
        <input
          type="checkbox"
          checked={query.quality !== null}
          onchange={(e) => (query!.quality = e.currentTarget.checked ? (item.quality ?? 0) : null)}
        />
        Quality min
      </label>
      {#if query.quality !== null}
        <input class="min" type="number" min="0" max="30" bind:value={query.quality} />
      {/if}
    </div>
    <label class="muted small">
      <input type="checkbox" bind:checked={query.online_only} /> Hanya penjual online
    </label>
  {/if}

  {#if mode}
    <button class="go" onclick={search} disabled={!league || busy}>
      {busy ? 'Mencari...' : 'Cari harga'}
    </button>
  {/if}

  {#if error}<p class="danger">{error}</p>{/if}

  {#if exchange}
    <div class="result">
      {#if exchange.typical !== null}
        <p class="typical">
          {#if exchange.typical >= 1}
            1 {exchange.want_text} ≈ <b>{fmtNum(exchange.typical)}</b> {exchange.have_text}
          {:else}
            <!-- cheap things read better the other way round -->
            1 {exchange.have_text} ≈ <b>{fmtNum(1 / exchange.typical)}</b> {exchange.want_text}
          {/if}
        </p>
        {#if exchange.stack && exchange.stack > 1}
          <p class="muted">Stack {exchange.stack} ≈ {fmtNum(exchange.typical * exchange.stack)} {exchange.have_text}</p>
        {/if}
      {:else}
        <p class="muted">Tidak ada penawaran.</p>
      {/if}
      <ol>
        {#each exchange.offers as o, i (i)}
          <li>
            <span class="price">{fmtNum(o.pay_amount)} <span class="cur">{o.pay_currency}</span></span>
            <span class="muted small">→ {fmtNum(o.get_amount)}{#if o.stock !== null} · stok {o.stock}{/if}</span>
            <span class="muted small">{age(o.indexed)}</span>
          </li>
        {/each}
      </ol>
      <p class="muted small">
        {exchange.total} penawaran. Harga khas = median 10 termurah, karena yang paling murah sering
        umpan.
      </p>
    </div>
  {/if}

  {#if result}
    <div class="result">
      <div class="row">
        <span><b>{result.total}</b> listing</span>
        <button class="link" onclick={() => copy(result!.url, 'url')}>
          {copied === 'url' ? 'Link disalin' : 'Salin link trade'}
        </button>
      </div>
      {#if result.listings.length === 0}
        <p class="muted">Tidak ada yang cocok. Coba matikan beberapa filter.</p>
      {/if}
      <ol>
        {#each result.listings as l (l.id)}
          <li>
            <span class="price">
              {#if l.price}{l.price.amount} <span class="cur">{l.price.currency}</span>{:else}-{/if}
            </span>
            <span class="muted small">{age(l.indexed)}{#if l.item_level} · i{l.item_level}{/if}</span>
            {#if l.whisper}
              <button class="link" onclick={() => copy(l.whisper!, l.id)}>
                {copied === l.id ? 'Disalin' : 'Whisper'}
              </button>
            {/if}
          </li>
        {/each}
      </ol>
      <p class="muted small">Termurah dulu. "Whisper" menyalin pesan; tempel sendiri di chat game.</p>
    </div>
  {/if}
</section>

<style>
  .extra {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 6px 10px;
    margin: 4px 0;
  }

  .row {
    display: flex;
    gap: 8px;
    align-items: center;
    justify-content: space-between;
  }

  select,
  .min {
    font: inherit;
    font-size: 12px;
    color: var(--text);
    background: var(--panel-2);
    border: 1px solid var(--border);
    border-radius: 4px;
    padding: 3px 6px;
  }

  select {
    flex: 1;
    min-width: 0;
  }

  .what {
    margin: 10px 0 6px;
    font-size: 13px;
  }

  .filters {
    list-style: none;
    margin: 0 0 6px;
    padding: 0;
    display: grid;
    gap: 4px;
  }

  .filters li {
    display: grid;
    grid-template-columns: auto 30px 1fr 56px;
    gap: 6px;
    align-items: center;
    font-size: 12px;
    color: #8fb8ff;
  }

  .filters li.off {
    color: var(--muted);
  }

  .filters li.unknown .text {
    text-decoration: line-through;
  }

  .kind {
    font-size: 10px;
    color: var(--muted);
    text-transform: uppercase;
  }

  .min {
    width: 100%;
    box-sizing: border-box;
  }

  .go {
    width: 100%;
    margin-top: 8px;
  }

  .result {
    margin-top: 12px;
    padding-top: 10px;
    border-top: 1px solid #221d17;
  }

  ol {
    margin: 8px 0;
    padding: 0;
    list-style: none;
    display: grid;
    gap: 4px;
  }

  ol li {
    display: grid;
    grid-template-columns: 1fr auto auto;
    gap: 8px;
    align-items: baseline;
  }

  .typical {
    margin: 0 0 4px;
    font-size: 15px;
  }

  .typical b {
    color: var(--gold);
  }

  .price {
    color: var(--gold);
    font-weight: 600;
  }

  .cur {
    font-weight: 400;
    color: var(--text);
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
