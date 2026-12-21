// Shared, live view of the Client.txt watcher. Subscribes to backend pushes once.
import { logStatus, onLogStatus, setLogPath, type LogEvent, type LogStatus } from './backend'
import { demoStatus, isDemo } from './demo'

export const log = $state<{ status: LogStatus | null; error: string | null }>({
  status: null,
  error: null,
})

let started = false

export function startLogStore() {
  if (started) return
  started = true
  if (isDemo()) {
    log.status = demoStatus()
    return
  }
  onLogStatus((s) => (log.status = s)).catch((e) => (log.error = String(e)))
  logStatus()
    .then((s) => (log.status = s))
    .catch((e) => (log.error = String(e)))
}

export async function changeLogPath(path: string | null) {
  log.status = await setLogPath(path)
}

/** Game timestamps have no zone; they are the player's local time. */
export const parseGameTime = (t: string) => new Date(t)

export function clock(t: string) {
  return parseGameTime(t).toLocaleTimeString('id-ID', { hour: '2-digit', minute: '2-digit' })
}

export function duration(ms: number) {
  const s = Math.max(0, Math.floor(ms / 1000))
  const h = Math.floor(s / 3600)
  const m = Math.floor((s % 3600) / 60)
  const sec = s % 60
  return h > 0 ? `${h}j ${m}m` : `${m}m ${String(sec).padStart(2, '0')}d`
}

export function describe(e: LogEvent): string {
  switch (e.type) {
    case 'session_start':
      return 'Game dibuka'
    case 'scene_entered':
      return `Masuk ${e.name}`
    case 'level_up':
      return `${e.character} naik ke level ${e.level}`
    case 'death':
      return `${e.character} mati`
    case 'passive_allocated':
      return `Passive diambil: ${e.name}`
    case 'passive_unallocated':
      return `Passive dilepas: ${e.name}`
    case 'passive_points_received':
      return `Dapat ${e.amount} ${e.weapon_set ? 'weapon set ' : ''}passive point`
    case 'chat': {
      const who = e.guild ? `<${e.guild}> ${e.sender}` : e.sender
      const dir = e.channel === 'whisper_from' ? 'dari' : e.channel === 'whisper_to' ? 'ke' : e.channel
      return `[${dir} ${who}] ${e.message}`
    }
    case 'player_joined':
      return `${e.name} masuk area`
    case 'player_left':
      return `${e.name} keluar area`
    case 'trade_accepted':
      return 'Trade berhasil'
    case 'trade_cancelled':
      return 'Trade batal'
    case 'afk':
      return e.on ? 'AFK aktif' : 'AFK mati'
    case 'game_focus':
      return e.focused ? 'Game fokus' : 'Game tidak fokus'
    case 'area_generated':
      return `Area ${e.area_id} (level ${e.area_level})`
    case 'loading_screen':
      return `Loading ${e.area} ${e.seconds.toFixed(1)} detik`
  }
}
