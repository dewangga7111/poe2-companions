import { describe, expect, it } from 'vitest'
import type { Affix, CraftFamily } from './backend'
import { addChance, chaosChance, eligible, percent, withinTries, type CraftState } from './craft'

const fam = (group: string, affix: Affix, levels: number[]): CraftFamily => ({
  group,
  affix,
  // best tier first, like poe-craft
  tiers: [...levels]
    .sort((a, b) => b - a)
    .map((level, i) => ({ tier: i + 1, id: `${group}${i}`, name: group, level, text: group, weight: 1 })),
})

const pool = [
  fam('Life', 'prefix', [1, 20, 50]),
  fam('Mana', 'prefix', [1, 20]),
  fam('Fire', 'suffix', [1, 30, 60]),
  fam('Cold', 'suffix', [1]),
]
const rare = (present: CraftState['present'] = [], ilvl = 100): CraftState => ({
  ilvl,
  rarity: 'rare',
  present,
  minModLevel: 0,
})

describe('crafting odds', () => {
  it('counts every tier that can roll the same', () => {
    expect(eligible(pool, rare())).toHaveLength(9)
    expect(addChance(pool, rare(), [{ group: 'Life', maxTier: 3 }])).toBeCloseTo(3 / 9)
    expect(addChance(pool, rare(), [{ group: 'Life', maxTier: 1 }])).toBeCloseTo(1 / 9)
  })

  it('respects item level and the minimum modifier level', () => {
    // ilvl 25: Life 1,20 / Mana 1,20 / Fire 1 / Cold 1
    expect(eligible(pool, rare([], 25))).toHaveLength(6)
    const greater = { ...rare(), minModLevel: 20 }
    expect(eligible(pool, greater).map((o) => o.tier.level)).toEqual([50, 20, 20, 60, 30])
  })

  it('skips groups on the item and full affix sides', () => {
    const s = rare([{ group: 'Life', affix: 'prefix' }])
    expect(addChance(pool, s, [{ group: 'Life', maxTier: 3 }])).toBe(0)
    const fullPrefixes = rare([
      { group: 'A', affix: 'prefix' },
      { group: 'B', affix: 'prefix' },
      { group: 'C', affix: 'prefix' },
    ])
    expect(addChance(pool, fullPrefixes, [{ group: 'Fire', maxTier: 3 }])).toBeCloseTo(3 / 4)
    expect(addChance(pool, { ...rare([{ group: 'Life', affix: 'prefix' }]), rarity: 'magic' }, [{ group: 'Mana', maxTier: 2 }])).toBe(0)
  })

  it('averages chaos over the removed modifier', () => {
    const s = rare([
      { group: 'Life', affix: 'prefix' },
      { group: 'Fire', affix: 'suffix' },
    ])
    const target = [{ group: 'Cold', maxTier: 1 }]
    // removing Life leaves 2+1+... options: Life3 Mana2 Cold1 = 6; removing Fire: Mana2 Fire3 Cold1 = 6
    expect(chaosChance(pool, s, target)).toBeCloseTo(1 / 6)
  })

  it('formats and compounds', () => {
    expect(withinTries(0.5, 2)).toBeCloseTo(0.75)
    expect(percent(0)).toBe('0%')
    expect(percent(0.123)).toBe('12.3%')
    expect(percent(0.00123)).toBe('0.12%')
  })

  it('leaves desecrated mods out of orb odds', () => {
    const withDesecrated = [...pool, { ...fam('AbyssLife', 'prefix', [65]), source: 'desecrated' as const }]
    expect(eligible(withDesecrated, rare())).toHaveLength(9)
  })
})
