<script lang="ts">
  import { onMount } from 'svelte'
  import { hotkeyStatus, setHotkey, type HotkeyStatus } from './backend'

  const DEFAULT = 'Ctrl+Shift+F12'
  const MODIFIER_CODES = /^(Control|Shift|Alt|Meta|OS)(Left|Right)?$/

  let status = $state<HotkeyStatus | null>(null)
  let recording = $state(false)
  let error = $state<string | null>(null)

  /** KeyboardEvent -> "Ctrl+Shift+F12", or null while only modifiers are held. */
  function combo(e: KeyboardEvent): string | null {
    if (MODIFIER_CODES.test(e.code)) return null
    const key = e.code.replace(/^Key/, '').replace(/^Digit/, '')
    const mods = [e.ctrlKey && 'Ctrl', e.altKey && 'Alt', e.shiftKey && 'Shift', e.metaKey && 'Super']
    return [...mods.filter(Boolean), key].join('+')
  }

  async function apply(text: string) {
    try {
      status = await setHotkey(text)
      error = null
    } catch (e) {
      error = String(e)
    }
  }

  function onKeydown(e: KeyboardEvent) {
    if (!recording) return
    e.preventDefault()
    if (e.code === 'Escape') {
      recording = false
      return
    }
    const text = combo(e)
    if (!text) return
    recording = false
    apply(text)
  }

  onMount(async () => {
    try {
      status = await hotkeyStatus()
    } catch (e) {
      error = String(e)
    }
  })
</script>

<section class="card">
  <h3>Hotkey</h3>
  <p class="muted">
    Tampilkan / sembunyikan app dari mana saja, juga saat di game. Tombol ini diambil Windows
    sebelum sampai ke game, jadi pilih kombinasi yang tidak dipakai di game.
  </p>

  {#if status}
    <div class="row">
      <button class={{ key: true, recording }} onclick={() => (recording = !recording)} onkeydown={onKeydown}>
        {#if recording}
          Tekan kombinasi... (Esc batal)
        {:else}
          {status.hotkey || 'Mati'}
        {/if}
      </button>
      {#if status.hotkey !== DEFAULT}
        <button onclick={() => apply(DEFAULT)}>Pakai default ({DEFAULT})</button>
      {/if}
      {#if status.hotkey}
        <button onclick={() => apply('')}>Matikan</button>
      {/if}
    </div>
  {/if}

  {#if error ?? status?.error}
    <p class="danger">{error ?? status?.error}</p>
  {/if}
</section>

<style>
  .row {
    display: flex;
    flex-wrap: wrap;
    gap: 8px;
    align-items: center;
    margin-top: 12px;
  }

  .key {
    min-width: 180px;
    font-family: ui-monospace, Consolas, monospace;
  }

  .key.recording {
    border-color: var(--gold);
    color: var(--gold);
  }

  .muted {
    color: var(--muted);
  }

  .danger {
    color: var(--danger);
  }
</style>
