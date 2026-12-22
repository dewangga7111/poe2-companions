import type { Affix, CraftFamily, CraftTier } from './backend'

/**
 * Chances for currency that adds one random modifier, and for Chaos Orb.
 *
 * PoE2 game data has no real spawn weights (only 0 or 1), so every tier that can
 * roll counts the same. Real weights differ a lot between tiers and mods, so
 * these numbers are estimates for comparing options, not exact odds.
 */

export type CraftState = {
  ilvl: number
  rarity: 'magic' | 'rare'
  /** Groups already on the item. */
  present: { group: string; affix: Affix }[]
  /** Lowest modifier level the currency may roll (greater and perfect orbs have one). */
  minModLevel: number
}

export type Target = { group: string; /** Worst tier that still counts, 1 = best only. */ maxTier: number }

export const affixLimit = (rarity: CraftState['rarity']) => (rarity === 'magic' ? 1 : 3)

/** Tiers that can be added to an item in this state. */
export function eligible(pool: CraftFamily[], s: CraftState): { family: CraftFamily; tier: CraftTier }[] {
  const limit = affixLimit(s.rarity)
  const count = (a: Affix) => s.present.filter((p) => p.affix === a).length
  const open = { prefix: count('prefix') < limit, suffix: count('suffix') < limit }
  const taken = new Set(s.present.map((p) => p.group))
  return pool.flatMap((family) =>
    // desecrated mods only come from Abyssal bones, never from these orbs
    family.source === 'desecrated' || !open[family.affix] || taken.has(family.group)
      ? []
      : family.tiers
          .filter((t) => t.level <= s.ilvl && t.level >= s.minModLevel)
          .map((tier) => ({ family, tier })),
  )
}

/** Chance that one added modifier is one of the targets. */
export function addChance(pool: CraftFamily[], s: CraftState, targets: Target[]): number {
  const options = eligible(pool, s)
  const total = options.reduce((a, o) => a + o.tier.weight, 0)
  if (total === 0) return 0
  const wanted = new Map(targets.map((t) => [t.group, t.maxTier]))
  const hit = options
    .filter((o) => o.tier.tier <= (wanted.get(o.family.group) ?? 0))
    .reduce((a, o) => a + o.tier.weight, 0)
  return hit / total
}

/**
 * Chaos Orb: removes one random modifier, then adds one. Targets already on the
 * item are not counted; pick targets that are missing.
 */
export function chaosChance(pool: CraftFamily[], s: CraftState, targets: Target[]): number {
  if (s.present.length === 0) return addChance(pool, s, targets)
  const each = s.present.map((removed) =>
    addChance(pool, { ...s, present: s.present.filter((p) => p !== removed) }, targets),
  )
  return each.reduce((a, p) => a + p, 0) / each.length
}

/** Chance to hit at least once in `n` tries. */
export const withinTries = (p: number, n: number) => 1 - (1 - p) ** n

export function percent(p: number) {
  if (p === 0) return '0%'
  if (p >= 0.995) return '100%'
  return p < 0.01 ? `${(p * 100).toPrecision(2)}%` : `${(p * 100).toFixed(1)}%`
}
