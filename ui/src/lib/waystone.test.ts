import { describe, expect, it } from 'vitest'
import { dangerous } from './WaystoneCheck.svelte'

describe('waystone check', () => {
  const lines = [
    '20% more Monster Life',
    'Players are periodically Cursed with Elemental Weakness',
    'Monsters have 50% increased Critical Hit Chance',
  ]

  it('marks lines that contain a phrase, ignoring case', () => {
    expect(dangerous(lines, ['cursed with'])).toEqual([lines[1]])
    expect(dangerous(lines, ['MONSTER LIFE', 'critical hit'])).toEqual([lines[0], lines[2]])
  })

  it('ignores empty phrases', () => {
    expect(dangerous(lines, ['', '  '])).toEqual([])
  })
})
