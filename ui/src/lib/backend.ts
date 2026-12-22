// Typed wrappers around Tauri commands defined in src-tauri/src.
import { invoke } from '@tauri-apps/api/core'
import { listen, type UnlistenFn } from '@tauri-apps/api/event'

export type AppInfo = {
  version: string
  os: string
  arch: string
  debug: boolean
  /** Dev aid: page to open at start, from env POE2_COMPANION_PAGE. */
  start_page: string | null
}

export type Rect = { x: number; y: number; width: number; height: number }

export type Monitor = {
  name: string
  rect: Rect
  scale: number
  primary: boolean
  /** The app window is on this monitor now. */
  current: boolean
}

export type WindowSettings = {
  /** Close button hides the window to the tray instead of quitting. */
  close_to_tray: boolean
  /** null = automatic (largest non-primary monitor) */
  start_monitor: string | null
  auto_monitor: string | null
}

export const appInfo = () => invoke<AppInfo>('app_info')
export const listMonitors = () => invoke<Monitor[]>('list_monitors')
export const moveToMonitor = (name: string) => invoke<void>('move_to_monitor', { name })
export const windowSettings = () => invoke<WindowSettings>('window_settings')
export const setStartMonitor = (name: string | null) => invoke<void>('set_start_monitor', { name })
export const setCloseToTray = (enabled: boolean) => invoke<void>('set_close_to_tray', { enabled })

// ---- Client.txt watcher (src-tauri/src/log_watch.rs, crates/poe-log) ----

export type ChatChannel =
  | 'local' | 'global' | 'trade' | 'party' | 'guild' | 'whisper_from' | 'whisper_to'

export type LogEvent =
  | { type: 'session_start' }
  | { type: 'area_generated'; area_level: number; area_id: string; seed: number }
  | { type: 'scene_entered'; name: string }
  | { type: 'loading_screen'; area: string; seconds: number }
  | { type: 'level_up'; character: string; class: string; level: number }
  | { type: 'death'; character: string }
  | { type: 'passive_allocated'; id: string; name: string }
  | { type: 'passive_unallocated'; id: string; name: string }
  | { type: 'passive_points_received'; amount: number; weapon_set: boolean }
  | { type: 'chat'; channel: ChatChannel; guild: string | null; sender: string; message: string }
  | { type: 'player_joined'; name: string }
  | { type: 'player_left'; name: string }
  | { type: 'trade_accepted' }
  | { type: 'trade_cancelled' }
  | { type: 'afk'; on: boolean }
  | { type: 'game_focus'; focused: boolean }

export type TradeRequest = {
  item: string
  price: string | null
  league: string | null
  stash: string | null
  left: number | null
  top: number | null
  note: string | null
}

export type Whisper = {
  at: string
  incoming: boolean
  player: string
  guild: string | null
  message: string
  trade: TradeRequest | null
}

/** Timestamps are the game's local time, "YYYY-MM-DDTHH:MM:SS". */
/** One map instance, including returns through portals (crates/poe-log MapRun). */
export type MapRun = {
  area_id: string
  name: string
  area_level: number
  started_at: string
  last_exit: string
  /** Closed stays inside; add now - inside_since while inside. */
  seconds: number
  inside_since: string | null
  deaths: number
  entries: number
}

export type Session = {
  maps: MapRun[]
  current_map: MapRun | null
  started_at: string | null
  last_seen: string | null
  character: { name: string; class: string; level: number } | null
  area: {
    name: string
    level: number | null
    id: string | null
    act: number | null
    entered_at: string
  } | null
  deaths: number
  death_log: {
    at: string
    area: string | null
    area_level: number | null
    character_level: number | null
  }[]
  acts: {
    act: number
    first_entered: string
    character_level_at_entry: number | null
    seconds: number
  }[]
  active_stay: { act: number; since: string } | null
  passives: { id: string; name: string; at: string }[]
  whispers: Whisper[]
  afk: boolean
  game_focused: boolean | null
  recent: { at: string; event: LogEvent }[]
}

export type LogStatus = {
  path: string | null
  auto_detected: boolean
  exists: boolean
  error: string | null
  session: Session
}

export const logStatus = () => invoke<LogStatus>('log_status')
export const setLogPath = (path: string | null) => invoke<LogStatus>('set_log_path', { path })
export const onLogStatus = (cb: (s: LogStatus) => void): Promise<UnlistenFn> =>
  listen<LogStatus>('log-status', (e) => cb(e.payload))

// ---- Phone notifications (src-tauri/src/notify.rs) ----

export type NotifyWhen = 'always' | 'away_or_unfocused' | 'afk_only'

export type NotifySettings = {
  enabled: boolean
  when: NotifyWhen
  discord_webhook: string | null
  ntfy_url: string | null
}

export const notifySettings = () => invoke<NotifySettings>('notify_settings')
export const setNotifySettings = (settings: NotifySettings) =>
  invoke<void>('set_notify_settings', { settings })
export const notifyTest = (settings: NotifySettings) => invoke<string>('notify_test', { settings })

// ---- Path of Building share links (src-tauri/src/pob_link.rs) ----

/** Raw build code behind a pobb.in or pastebin.com link. */
export const fetchPobLink = (link: string) => invoke<string>('fetch_pob_link', { link })

// ---- global hotkey (src-tauri/src/hotkey.rs) ----

export type HotkeyStatus = {
  /** Saved hotkey text, e.g. "Ctrl+Shift+F12"; empty = off. */
  hotkey: string
  /** Why the saved hotkey could not be registered, if it could not. */
  error: string | null
}

export const hotkeyStatus = () => invoke<HotkeyStatus>('hotkey_status')
/** Registers the new hotkey; rejects with a readable message and keeps the old one on failure. */
export const setHotkey = (hotkey: string) => invoke<HotkeyStatus>('set_hotkey', { hotkey })

// ---- copied items (crates/poe-item, src-tauri/src/item_watch.rs) ----

export type Rarity = 'normal' | 'magic' | 'rare' | 'unique' | 'currency' | 'gem' | 'other'
/** `pseudo` is a trade-site total over several lines, only in search filters. */
export type ModKind = 'implicit' | 'enchant' | 'rune' | 'prefix' | 'suffix' | 'unique' | 'explicit' | 'pseudo'
export type DamageType = 'physical' | 'fire' | 'cold' | 'lightning' | 'chaos'

export type Stat = {
  text: string
  /** `text` with numbers replaced by `#`. */
  template: string
  values: number[]
  ranges: ([number, number] | null)[]
}

export type ItemMod = {
  kind: ModKind
  name: string | null
  tier: number | null
  tags: string[]
  fractured: boolean
  desecrated: boolean
  crafted: boolean
  stats: Stat[]
}

export type Item = {
  class: string
  rarity: Rarity
  name: string | null
  base: string
  item_level: number | null
  quality: number | null
  requirements: { level: number | null; str: number | null; dex: number | null; int: number | null }
  sockets: string | null
  stack_size: [number, number] | null
  waystone_tier: number | null
  gem_level: number | null
  weapon: {
    damage: { kind: DamageType; min: number; max: number }[]
    crit: number | null
    attacks_per_second: number | null
    reload_time: number | null
  } | null
  defences: {
    armour: number | null
    evasion: number | null
    energy_shield: number | null
    block: number | null
  }
  properties: { name: string; value: string; augmented: boolean }[]
  granted_skills: string[]
  mods: ItemMod[]
  corrupted: boolean
  unidentified: boolean
  mirrored: boolean
  fractured: boolean
  /** Copied with Ctrl+Alt+C: tiers and roll ranges known. */
  advanced: boolean
}

export type CopiedItem = { at: number; text: string; item: Item }
export type ItemStatus = { last: CopiedItem | null; error: string | null }

export const itemStatus = () => invoke<ItemStatus>('item_status')
export const parseItemText = (text: string) => invoke<Item>('parse_item_text', { text })
export const onItemCopied = (cb: (c: CopiedItem) => void): Promise<UnlistenFn> =>
  listen<CopiedItem>('item-copied', (e) => cb(e.payload))

// ---- trade site price check (crates/poe-trade, src-tauri/src/trade.rs) ----

export type League = { id: string; text: string }

export type StatFilter = {
  /** Trade stat id; null when the line could not be matched (never sent). */
  id: string | null
  text: string
  kind: ModKind
  value: number | null
  min: number | null
  max: number | null
  enabled: boolean
}

export type ItemQuery = {
  base: string | null
  name: string | null
  filters: StatFilter[]
  online_only: boolean
  corrupted: boolean | null
  /** Minimum item level and quality; null = any. */
  item_level: number | null
  quality: number | null
}

export type Listing = {
  id: string
  price: { amount: number; currency: string } | null
  indexed: string | null
  account: string | null
  online: boolean
  whisper: string | null
  name: string
  base: string
  item_level: number | null
  corrupted: boolean
  mods: string[]
}

export type PriceResult = { total: number; league: string; url: string; listings: Listing[] }

export const tradeLeagues = () => invoke<League[]>('trade_leagues')
export const tradeSettings = () => invoke<{ league: string | null }>('trade_settings')
export const setTradeLeague = (league: string | null) => invoke<void>('set_trade_league', { league })
/** Default search for an item text; filters can be changed before searching. */
export const priceQuery = (text: string) => invoke<ItemQuery>('price_query', { text })
export const priceSearch = (league: string, query: ItemQuery) =>
  invoke<PriceResult>('price_search', { league, query })

export type Offer = {
  pay_currency: string
  pay_amount: number
  get_currency: string
  get_amount: number
  stock: number | null
  indexed: string | null
}

export type CurrencyResult = {
  league: string
  want: string
  want_text: string
  have: string
  have_text: string
  total: number
  /** Median of the cheapest offers, in `have` per one `want`. */
  typical: number | null
  stack: number | null
  offers: Offer[]
}

/** Price a stackable item on the bulk exchange; `have` defaults to exalted (divine for exalted). */
export const currencyPrice = (league: string, text: string, have: string | null = null) =>
  invoke<CurrencyResult>('currency_price', { league, text, have })
export const isExchangeItem = (text: string) => invoke<boolean>('is_exchange_item', { text })

// ---- long-term history (src-tauri/src/history.rs) ----

export type DayStats = {
  /** YYYY-MM-DD */
  day: string
  active_minutes: number
  maps: number
  map_seconds: number
  deaths: number
  level_ups: number
}

export type HistoryView = {
  days: DayStats[]
  totals: {
    active_minutes: number
    maps: number
    map_seconds: number
    deaths: number
    first_day: string | null
  }
}

/** The last `days` days up to today, empty days included. */
export const history = (days: number) => invoke<HistoryView>('history', { days })

// ---- passive timeline (history.rs) ----

export type PassiveEvent = {
  at: string
  level: number | null
  node_id: string
  name: string
  allocated: boolean
}

export type PassiveTimeline = {
  /** Empty when the log had not named the character yet. */
  character: string
  class: string
  events: PassiveEvent[]
}

export const passiveTimelines = () => invoke<PassiveTimeline[]>('passive_timelines')

// ---- PoE account through OAuth (account.rs) ----

export type AccountSettings = { client_id: string; redirect_port: number; contact: string }
export type AccountStatus = {
  configured: boolean
  username: string | null
  expires_at: number | null
  redirect_uri: string
}

/** Item as the official API returns it; only the fields the app shows. */
export type ApiItem = {
  name: string
  typeLine: string
  baseType: string
  rarity?: string
  ilvl: number
  inventoryId?: string
  implicitMods?: string[] | { description: string }[]
  explicitMods?: string[] | { description: string }[]
  enchantMods?: string[]
  runeMods?: string[]
  socketedItems?: ApiItem[]
}

export type ApiCharacter = {
  id: string
  name: string
  realm: string
  class: string
  league?: string
  level: number
  experience: number
  current?: boolean
  equipment?: ApiItem[]
  skills?: ApiItem[]
  jewels?: ApiItem[]
  passives?: { hashes: number[]; specialisations?: Record<string, number[]>; quest_stats?: string[] }
}

export const accountSettings = () => invoke<AccountSettings>('account_settings')
export const setAccountSettings = (account: AccountSettings) => invoke<void>('set_account_settings', { account })
export const accountStatus = () => invoke<AccountStatus>('account_status')
export const accountLogin = () => invoke<string>('account_login')
export const accountLogout = () => invoke<void>('account_logout')
export const accountCharacters = () => invoke<ApiCharacter[]>('account_characters')
export const accountCharacter = (name: string) => invoke<ApiCharacter>('account_character', { name })

// ---- crafting (crates/poe-craft, src-tauri/src/craft.rs) ----

export type CraftBase = { name: string; item_class: string; drop_level: number }
export type Affix = 'prefix' | 'suffix'
export type CraftTier = { tier: number; id: string; name: string; level: number; text: string; weight: number }
/** `desecrated` mods come from Abyssal bones, not from orbs. */
export type CraftFamily = { source?: 'normal' | 'desecrated'; affix: Affix; group: string; tiers: CraftTier[] }

export const craftBases = () => invoke<CraftBase[]>('craft_bases')
export const craftPool = (base: string) => invoke<CraftFamily[]>('craft_pool', { base })

/** Fastest finished time per act across characters (history.rs). */
export type ActBest = { act: number; seconds: number; character: string }
export const actBests = () => invoke<ActBest[]>('act_bests')

/** Loot value (exalted orbs) entered for a finished map run (history.rs). */
export type MapLoot = { started_at: string; area_id: string; loot: number }
export const mapLoot = () => invoke<MapLoot[]>('map_loot')
export const setMapLoot = (started_at: string, area_id: string, loot: number | null) =>
  invoke<void>('set_map_loot', { startedAt: started_at, areaId: area_id, loot })

/** Skills and passives of an account character at one level (history.rs). */
export type CharacterSnapshot = {
  level: number
  taken_at: string
  skills: { name: string; supports: string[] }[]
  passives: number[]
}
export const characterSnapshots = (character: string) =>
  invoke<CharacterSnapshot[]>('character_snapshots', { character })

/** Imported `.build` files (builds.rs); parse with `parseGuide`. */
export const buildsList = () => invoke<import('./buildguide').RawBuild[]>('builds_list')
export const buildImport = (content: string) => invoke<import('./buildguide').RawBuild>('build_import', { content })
export const buildDelete = (file: string) => invoke<void>('build_delete', { file })
/** Gem names and art URLs by metadata path, from the RePoE data the crafting page uses. */
export type GemInfo = { name: string; icon: string | null }
export const gemInfo = (ids: string[]) => invoke<Record<string, GemInfo>>('gem_info', { ids })
/** Inventory art URLs of item bases by name. */
export const baseIcons = (names: string[]) => invoke<Record<string, string>>('base_icons', { names })
/** Opens the https link stored inside an imported build, in the default browser. */
export const buildOpenLink = (file: string) => invoke<void>('build_open_link', { file })
