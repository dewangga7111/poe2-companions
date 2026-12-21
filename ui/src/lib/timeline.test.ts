import { describe, expect, it } from 'vitest'
import type { PassiveEvent } from './backend'
import { respecs, stepsByLevel } from './timeline'

const ev = (node_id: string, level: number | null, allocated = true): PassiveEvent => ({
  at: '2026-12-14 10:00:00',
  level,
  node_id,
  name: node_id.toUpperCase(),
  allocated,
})

describe('passive timeline', () => {
  it('groups by level and replays what is taken', () => {
    const steps = stepsByLevel([ev('a', 2), ev('b', 2), ev('c', 3), ev('b', 3, false), ev('d', 5)])
    expect(steps.map((s) => s.level)).toEqual([2, 3, 5])
    expect(steps[0].taken).toEqual(['a', 'b'])
    expect(steps[1].gained.map((e) => e.node_id)).toEqual(['c'])
    expect(steps[1].lost.map((e) => e.node_id)).toEqual(['b'])
    expect(steps[2].taken).toEqual(['a', 'c', 'd'])
  })

  it('counts a node logged for both weapon sets once', () => {
    const steps = stepsByLevel([ev('a', 2), ev('a', 2), ev('a', 3, false)])
    expect(steps[0].gained).toHaveLength(1)
    expect(steps[1].lost).toHaveLength(0)
    expect(steps[1].taken).toEqual(['a'])
  })

  it('ignores removals of nodes taken before the log', () => {
    const steps = stepsByLevel([ev('old', 10, false)])
    expect(steps[0].lost).toEqual([])
    expect(respecs(steps)).toEqual([])
  })

  it('lists respecs newest first', () => {
    const steps = stepsByLevel([ev('a', 2), ev('b', 2), ev('a', 4, false), ev('b', 6, false)])
    expect(respecs(steps).map((e) => e.node_id)).toEqual(['b', 'a'])
  })
})
