// Build guides from `.build` files: the JSON build sites (Mobalytics and others)
// export, with passives by node id, skills with supports, and target gear per level.

/** The file as stored by the backend (`file` is added there). */
export type RawBuild = {
  file?: string
  name?: string
  author?: string
  link?: string
  ascendancy?: string
  passives?: { id: string; weapon_set?: number }[]
  skills?: { id: string; level_interval?: number[]; support_skills?: { id: string }[] }[]
  inventory_slots?: { inventory_id: string; additional_text?: string; level_interval?: number[] }[]
}

export type LevelRange = { from: number; to: number }
export type GuideSkill = LevelRange & { id: string; supports: string[] }
export type GuideGear = LevelRange & { slot: string; base: string; mods: string[] }
export type GuidePassive = { id: string; /** 0 = always, 1 or 2 = only with that weapon set */ weaponSet: number }

export type Guide = {
  file: string
  name: string
  author: string | null
  link: string | null
  /** Such as `Duelist1`, as the tree export names ascendancies. */
  ascendancy: string | null
  className: string | null
  passives: GuidePassive[]
  skills: GuideSkill[]
  gear: GuideGear[]
}

const range = (r: number[] | undefined): LevelRange => ({
  from: Number.isFinite(r?.[0]) ? r![0] : 1,
  to: Number.isFinite(r?.[1]) ? r![1] : 100,
})

export function parseGuide(raw: RawBuild): Guide {
  const ascendancy = raw.ascendancy?.trim() || null
  return {
    file: raw.file ?? '',
    name: raw.name?.trim() || 'Build',
    author: raw.author?.trim() || null,
    link: raw.link && /^https:\/\//.test(raw.link) ? raw.link : null,
    ascendancy,
    className: ascendancy ? ascendancy.replace(/\d+$/, '') || null : null,
    passives: (raw.passives ?? [])
      .filter((p) => typeof p?.id === 'string')
      .map((p) => ({ id: p.id, weaponSet: p.weapon_set === 1 || p.weapon_set === 2 ? p.weapon_set : 0 })),
    skills: (raw.skills ?? [])
      .filter((s) => typeof s?.id === 'string')
      .map((s) => ({
        id: s.id,
        supports: (s.support_skills ?? []).map((x) => x.id).filter((x) => typeof x === 'string'),
        ...range(s.level_interval),
      })),
    gear: (raw.inventory_slots ?? [])
      .filter((g) => typeof g?.inventory_id === 'string')
      .map((g) => {
        const [base = '', ...lines] = (g.additional_text ?? '').split('\n').map((l) => l.trim())
        return {
          slot: g.inventory_id,
          base,
          mods: lines.filter(Boolean).map((l) => l.replace(/^\d+\.\s*/, '')),
          ...range(g.level_interval),
        }
      }),
  }
}

export const activeAt = (r: LevelRange, level: number) => level >= r.from && level <= r.to

const ROMAN: Record<string, string> = { One: 'I', Two: 'II', Three: 'III', Four: 'IV', Five: 'V' }

/**
 * Readable name from a gem metadata path when the real name is not known yet:
 * `Metadata/Items/Gems/SupportGemRageThree` becomes `Rage III`. The game name can
 * differ (`MartialTempoTwo` is "Rapid Attacks II"), so prefer the names from RePoE.
 */
export function gemFallback(id: string): string {
  const last = id.split('/').pop() ?? id
  const bare = last.replace(/^(Unique)?(Skill|Support)Gem/, '') || last
  const words = bare.match(/[A-Z][a-z]*|[a-z]+|\d+/g) ?? [bare]
  const tail = words.at(-1)!
  if (words.length > 1 && ROMAN[tail]) words[words.length - 1] = ROMAN[tail]
  return words.join(' ')
}

const SLOT: Record<string, string> = {
  Weapon1: 'Senjata (set 1)',
  Offhand1: 'Off-hand (set 1)',
  Weapon2: 'Senjata (set 2)',
  Offhand2: 'Off-hand (set 2)',
  Helm1: 'Helm',
  BodyArmour1: 'Body armour',
  Gloves1: 'Gloves',
  Boots1: 'Boots',
  Amulet1: 'Amulet',
  Belt1: 'Belt',
  Ring1: 'Ring kiri',
  Ring2: 'Ring kanan',
  Flask1: 'Flask',
  Charm1: 'Charm',
}
const SLOT_ORDER = Object.keys(SLOT)

export const slotLabel = (slot: string) => SLOT[slot] ?? slot

/** Gear in paperdoll order, then by the level it comes in. */
export const sortGear = (gear: GuideGear[]) =>
  [...gear].sort((a, b) => {
    const ia = SLOT_ORDER.indexOf(a.slot)
    const ib = SLOT_ORDER.indexOf(b.slot)
    return (ia < 0 ? 99 : ia) - (ib < 0 ? 99 : ib) || a.from - b.from
  })
