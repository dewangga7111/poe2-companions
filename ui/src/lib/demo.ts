// Demo data for previewing the UI in a plain browser (`vite dev`, then open `/?demo&page=tree`).
// Only active outside Tauri, so the real app never shows it.
import type { CopiedItem, CurrencyResult, Item, ItemQuery, LogStatus, PriceResult } from './backend'
import demoItemData from './demo-item.json'

export const isDemo = () =>
  new URLSearchParams(location.search).has('demo') && !('__TAURI_INTERNALS__' in window)

const at = (minutesAgo: number) => {
  const d = new Date(Date.now() - minutesAgo * 60_000)
  const pad = (n: number) => String(n).padStart(2, '0')
  return `${d.getFullYear()}-${pad(d.getMonth() + 1)}-${pad(d.getDate())}T${pad(d.getHours())}:${pad(d.getMinutes())}:${pad(d.getSeconds())}`
}

export function demoStatus(): LogStatus {
  return {
    path: 'C:\\demo\\Client.txt',
    auto_detected: true,
    exists: true,
    error: null,
    session: {
      started_at: at(60),
      last_seen: at(0),
      character: { name: 'Demo_Exile', class: 'Duelist', level: 12 },
      area: { name: 'The Grelwood', level: 9, id: 'G1_5', act: 1, entered_at: at(4) },
      deaths: 1,
      death_log: [{ at: at(20), area: 'Clearfell', area_level: 3, character_level: 6 }],
      acts: [{ act: 1, first_entered: at(55), character_level_at_entry: 1, seconds: 2900 }],
      active_stay: { act: 1, since: at(4) },
      passives: [
        { id: 'attack_speed25', name: 'Attack Damage', at: at(30) },
        { id: 'projectiles18', name: 'Projectile Damage', at: at(15) },
        { id: 'strength37', name: 'Attribute', at: at(10) },
      ],
      whispers: [],
      afk: false,
      game_focused: true,
      recent: [],
    },
  }
}

/** A small Duelist plan through the demo passives, used when no plan is saved. */
export const DEMO_PLAN = {
  version: '1.0.0',
  classIndex: 3,
  allocated: [
    '10364', '10909', '16489', '17248', '21280', '21746', '24647', '28050', '28556',
    '29517', '32701', '42500', '43691', '48401', '50986', '53960', '55342', '56045',
    '59881', '59915', '60505', '61196', '61312', '65009', '7741', '8975',
  ],
}

/** Parsed by poe-item from crates/poe-item/tests/items/; `?item=currency` picks the currency. */
export const demoItem = (): CopiedItem => {
  const which = new URLSearchParams(location.search).get('item') === 'currency' ? 'currency' : 'weapon'
  const data = demoItemData[which]
  return { at: Date.now() - 30_000, text: data.text, item: data.item as Item }
}

export const demoCurrency = (): CurrencyResult => ({
  league: 'Demo League',
  want: 'exalted',
  want_text: 'Exalted Orb',
  have: 'divine',
  have_text: 'Divine Orb',
  total: 23,
  typical: 0.0035,
  stack: 1234,
  offers: [300, 290, 285, 280, 270].map((n, i) => ({
    pay_currency: 'divine',
    pay_amount: 1,
    get_currency: 'exalted',
    get_amount: n,
    stock: 100 * (i + 1),
    indexed: new Date(Date.now() - (i + 1) * 3_600_000).toISOString(),
  })),
})

export const demoQuery = (): ItemQuery => ({
  base: 'Gemini Crossbow',
  name: null,
  online_only: true,
  corrupted: true,
  filters: [
    { id: 'enchant.x', text: '45% increased Elemental Damage with Attacks', kind: 'enchant', value: 45, min: 40, max: null, enabled: false },
    { id: 'fractured.x', text: 'Adds 10 to 273 Lightning Damage', kind: 'prefix', value: 141.5, min: 127.3, max: null, enabled: true },
    { id: 'explicit.y', text: 'Adds 24 to 51 Physical Damage', kind: 'prefix', value: 37.5, min: 33.7, max: null, enabled: true },
    { id: null, text: 'Some line the trade site does not know', kind: 'suffix', value: 3, min: 2, max: null, enabled: false },
    { id: 'explicit.z', text: '18% increased Attack Speed', kind: 'suffix', value: 18, min: 16, max: null, enabled: true },
  ],
})

export const demoResult = (): PriceResult => ({
  total: 37,
  league: 'Demo League',
  url: 'https://www.pathofexile.com/trade2/search/poe2/Demo/abc',
  listings: [
    [1, 'exalted', 3], [3, 'exalted', 20], [5, 'exalted', 90], [1, 'divine', 300], [2, 'divine', 2000],
  ].map(([amount, currency, minutes], i) => ({
    id: `demo${i}`,
    price: { amount: amount as number, currency: currency as string },
    indexed: new Date(Date.now() - (minutes as number) * 60_000).toISOString(),
    account: `Seller${i}#0000`,
    online: true,
    whisper: `@Demo${i} Hi, I would like to buy your item`,
    name: 'Demo Name',
    base: 'Gemini Crossbow',
    item_level: 80 + i,
    corrupted: false,
    mods: [],
  })),
})
