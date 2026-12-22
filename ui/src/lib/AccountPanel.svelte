<script lang="ts">
  import { onMount } from 'svelte'
  import {
    accountCharacter,
    accountCharacters,
    accountLogin,
    accountLogout,
    accountSettings,
    accountStatus,
    characterSnapshots,
    setAccountSettings,
    type AccountSettings,
    type AccountStatus,
    type ApiCharacter,
    type ApiItem,
    type CharacterSnapshot,
  } from './backend'
  import { isDemo } from './demo'
  import { nav } from './nav.svelte'
  import { treeCompare } from './tree/compare.svelte'

  let status = $state<AccountStatus | null>(null)
  let form = $state<AccountSettings>({ client_id: '', redirect_port: 8080, contact: '' })
  let editing = $state(false)
  let busy = $state(false)
  let error = $state<string | null>(null)
  let characters = $state.raw<ApiCharacter[]>([])
  let detail = $state.raw<ApiCharacter | null>(null)
  let snapshots = $state.raw<CharacterSnapshot[]>([])

  async function refresh() {
    status = await accountStatus()
    form = await accountSettings()
  }

  onMount(async () => {
    if (isDemo()) {
      status = { configured: false, username: null, expires_at: null, redirect_uri: 'http://127.0.0.1:8080/callback' }
      return
    }
    try {
      await refresh()
      if (status?.username) await loadCharacters()
    } catch (e) {
      error = String(e)
    }
  })

  async function run(f: () => Promise<void>) {
    busy = true
    error = null
    try {
      await f()
    } catch (e) {
      error = String(e)
    } finally {
      busy = false
    }
  }

  const save = () =>
    run(async () => {
      await setAccountSettings({ ...form, redirect_port: Number(form.redirect_port) || 8080 })
      editing = false
      await refresh()
    })

  const login = () =>
    run(async () => {
      await accountLogin()
      await refresh()
      await loadCharacters()
    })

  const logout = () =>
    run(async () => {
      await accountLogout()
      characters = []
      detail = null
      await refresh()
    })

  async function loadCharacters() {
    characters = (await accountCharacters()).sort((a, b) => b.level - a.level)
  }

  const open = (name: string) =>
    run(async () => {
      detail = await accountCharacter(name)
      // opening the detail also saved a snapshot for this level
      snapshots = await characterSnapshots(name)
    })

  function snapshotOnTree(c: ApiCharacter, s: CharacterSnapshot) {
    treeCompare.source = {
      label: `${c.name} (akun), level ${s.level}`,
      keys: s.passives.map(String),
      className: c.class,
    }
    nav.page = 'tree'
  }

  function showOnTree(c: ApiCharacter) {
    treeCompare.source = {
      label: `${c.name} (akun), level ${c.level}`,
      keys: (c.passives?.hashes ?? []).map(String),
      className: c.class,
    }
    nav.page = 'tree'
  }

  const mods = (list: ApiItem['explicitMods']) =>
    (list ?? []).map((m) => (typeof m === 'string' ? m : m.description))
  const title = (i: ApiItem) => [i.name, i.typeLine].filter(Boolean).join(' ')
  const expires = (t: number) => new Date(t * 1000).toLocaleString('id-ID')
</script>

<section class="card wide">
  <div class="head">
    <h3>Akun Path of Exile (OAuth)</h3>
    {#if status?.configured && !editing}
      <button class="link" onclick={() => (editing = true)}>Atur client id</button>
    {/if}
  </div>

  {#if status && (!status.configured || editing)}
    <p class="muted">
      API akun resmi butuh <b>client id</b> yang didaftarkan ke GGG. Saat ini GGG tidak menerima
      pendaftaran aplikasi baru, jadi bagian ini hanya bisa dipakai kalau kamu sudah punya client id
      (public client). Redirect URI yang didaftarkan harus sama dengan
      <code>http://127.0.0.1:{form.redirect_port}/callback</code>.
    </p>
    <div class="form">
      <label>Client id <input bind:value={form.client_id} placeholder="contoh: myapp" /></label>
      <label>Port redirect <input type="number" min="1024" max="65535" bind:value={form.redirect_port} /></label>
      <label>Kontak (untuk User-Agent) <input bind:value={form.contact} placeholder="email atau URL" /></label>
    </div>
    <button onclick={save} disabled={busy}>Simpan</button>
    {#if editing}<button onclick={() => (editing = false)}>Batal</button>{/if}
  {:else if status}
    {#if status.username}
      <p>
        Masuk sebagai <b>{status.username}</b>
        {#if status.expires_at}<span class="muted small">· token berlaku sampai {expires(status.expires_at)}</span>{/if}
      </p>
      <button onclick={() => run(loadCharacters)} disabled={busy}>Muat ulang karakter</button>
      <button onclick={logout} disabled={busy}>Keluar</button>
    {:else}
      <p class="muted">Login membuka halaman pathofexile.com di browser. App hanya minta izin baca profil dan karakter.</p>
      <button onclick={login} disabled={busy}>{busy ? 'Menunggu login di browser...' : 'Login dengan akun PoE'}</button>
    {/if}
  {/if}
  {#if error}<p class="danger">{error}</p>{/if}

  {#if characters.length}
    <table>
      <thead><tr><th>Karakter</th><th>Class</th><th>Level</th><th>League</th><th></th></tr></thead>
      <tbody>
        {#each characters as c (c.id)}
          <tr class={{ on: detail?.id === c.id }}>
            <td>{c.name}</td>
            <td>{c.class}</td>
            <td>{c.level}</td>
            <td class="muted">{c.league ?? '-'}</td>
            <td><button class="link" onclick={() => open(c.name)} disabled={busy}>Detail</button></td>
          </tr>
        {/each}
      </tbody>
    </table>
  {/if}

  {#if detail}
    <div class="detail">
      <div class="head">
        <h4>{detail.name} · {detail.class} {detail.level}</h4>
        <button onclick={() => showOnTree(detail!)}>Lihat tree di Skill Tree ({detail.passives?.hashes.length ?? 0} node)</button>
      </div>
      {#if detail.skills?.length}
        <h4>Skill</h4>
        <ul>
          {#each detail.skills as s, i (i)}
            <li>
              {title(s)}
              {#if s.socketedItems?.length}<span class="muted"> + {s.socketedItems.map(title).join(', ')}</span>{/if}
            </li>
          {/each}
        </ul>
      {/if}
      {#if snapshots.length}
        <h4>Snapshot per level ({snapshots.length})</h4>
        <table>
          <thead><tr><th>Level</th><th>Skill (support)</th><th>Diambil</th><th></th></tr></thead>
          <tbody>
            {#each [...snapshots].reverse() as s (s.level)}
              <tr>
                <td>{s.level}</td>
                <td>
                  {#each s.skills as k, i (i)}
                    <div>{k.name}{#if k.supports.length}<span class="muted"> ({k.supports.join(', ')})</span>{/if}</div>
                  {/each}
                </td>
                <td class="muted">{s.taken_at}</td>
                <td><button class="link" onclick={() => snapshotOnTree(detail!, s)}>Tree</button></td>
              </tr>
            {/each}
          </tbody>
        </table>
        <p class="muted small">Snapshot disimpan setiap kali detail karakter dibuka; satu per level, yang terbaru.</p>
      {/if}
      <h4>Gear</h4>
      <div class="gear">
        {#each detail.equipment ?? [] as item, i (i)}
          <div class="item">
            <div class="slot muted">{item.inventoryId ?? ''}</div>
            <div class={['name', item.rarity?.toLowerCase()]}>{title(item)}</div>
            {#each [...mods(item.implicitMods), ...mods(item.runeMods), ...mods(item.explicitMods)] as m, j (j)}
              <div class="mod">{m}</div>
            {/each}
          </div>
        {/each}
      </div>
    </div>
  {/if}
</section>

<style>
  .wide {
    max-width: 900px;
  }

  .head {
    display: flex;
    justify-content: space-between;
    align-items: center;
    gap: 8px;
  }

  .form {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(200px, 1fr));
    gap: 8px;
    margin: 8px 0;
  }

  label {
    display: grid;
    gap: 3px;
    font-size: 12px;
    color: var(--muted);
  }

  table {
    width: 100%;
    margin-top: 12px;
    border-collapse: collapse;
    font-size: 13px;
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

  tr.on td {
    background: var(--panel-2);
  }

  .detail {
    margin-top: 14px;
  }

  h4 {
    margin: 12px 0 6px;
    font-size: 13px;
  }

  ul {
    margin: 0;
    padding-left: 18px;
    font-size: 13px;
  }

  .gear {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(230px, 1fr));
    gap: 8px;
  }

  .item {
    padding: 6px 8px;
    border: 1px solid var(--border);
    border-radius: 4px;
    font-size: 12px;
  }

  .slot {
    font-size: 11px;
  }

  .name {
    margin-bottom: 3px;
  }

  .name.rare {
    color: #e6d26b;
  }

  .name.magic {
    color: #8888ff;
  }

  .name.unique {
    color: #c86a30;
  }

  .mod {
    color: #8fa6e0;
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
