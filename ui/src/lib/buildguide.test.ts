import { describe, expect, it } from 'vitest'
import { activeAt, gemFallback, parseGuide, slotLabel, sortGear } from './buildguide'

// shaped like an exported .build file; names are made up
const raw = {
  file: 'Test.json',
  name: ' Test Build ',
  author: 'someone',
  link: 'https://example.com/build',
  ascendancy: 'Duelist1',
  passives: [{ id: 'melee23_' }, { id: 'two_handed7', weapon_set: 1 }, { id: 'x', weapon_set: 2 }],
  skills: [
    { id: 'Metadata/Items/Gems/SkillGemChargedSlash', support_skills: [{ id: 'Metadata/Items/Gems/SupportGemRageThree' }] },
    { id: 'Metadata/Items/Gems/SkillGemBerserk', level_interval: [58, 100] },
  ],
  inventory_slots: [
    { inventory_id: 'Ring1', additional_text: 'Amethyst Ring\n1. +60 to maximum Life\n2. +30% to Cold Resistance', level_interval: [20, 100] },
    { inventory_id: 'Weapon1', additional_text: 'Greatsword', level_interval: [73, 100] },
    { inventory_id: 'Flask1', level_interval: [1, 100] },
  ],
}

describe('parseGuide', () => {
  const g = parseGuide(raw)

  it('reads the header and the class from the ascendancy', () => {
    expect(g.name).toBe('Test Build')
    expect(g.className).toBe('Duelist')
    expect(g.link).toBe('https://example.com/build')
    expect(parseGuide({ link: 'javascript:alert(1)' }).link).toBeNull()
  })

  it('keeps weapon set passives apart', () => {
    expect(g.passives.map((p) => p.weaponSet)).toEqual([0, 1, 2])
  })

  it('reads skills with level ranges', () => {
    expect(g.skills[0]).toMatchObject({ from: 1, to: 100, supports: ['Metadata/Items/Gems/SupportGemRageThree'] })
    expect(activeAt(g.skills[1], 40)).toBe(false)
    expect(activeAt(g.skills[1], 58)).toBe(true)
  })

  it('splits gear text into base and mods', () => {
    expect(g.gear[0]).toMatchObject({ base: 'Amethyst Ring', mods: ['+60 to maximum Life', '+30% to Cold Resistance'], from: 20 })
    expect(g.gear[2]).toMatchObject({ base: '', mods: [] })
    expect(sortGear(g.gear).map((x) => x.slot)).toEqual(['Weapon1', 'Ring1', 'Flask1'])
    expect(slotLabel('Ring1')).toBe('Ring kiri')
  })

  it('survives an empty file', () => {
    expect(parseGuide({})).toMatchObject({ name: 'Build', passives: [], skills: [], gear: [], className: null })
  })
})

describe('gemFallback', () => {
  it('turns metadata paths into readable names', () => {
    expect(gemFallback('Metadata/Items/Gems/SupportGemRageThree')).toBe('Rage III')
    expect(gemFallback('Metadata/Items/Gems/UniqueSkillGemRendingDash')).toBe('Rending Dash')
    expect(gemFallback('Metadata/Items/Gems/SkillGemShockAndAwe')).toBe('Shock And Awe')
  })
})
