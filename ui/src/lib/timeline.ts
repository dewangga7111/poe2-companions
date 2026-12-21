import type { PassiveEvent } from './backend'

export type LevelStep = {
  level: number | null
  gained: PassiveEvent[]
  lost: PassiveEvent[]
  /** Node ids taken after this step. */
  taken: string[]
}

/**
 * Replays the passive changes and groups them by character level, in log order.
 * A node logged twice in a row (once per weapon set) counts once.
 */
export function stepsByLevel(events: PassiveEvent[]): LevelStep[] {
  const taken = new Map<string, number>()
  const steps: LevelStep[] = []
  for (const e of events) {
    let step = steps[steps.length - 1]
    if (!step || step.level !== e.level) {
      step = { level: e.level, gained: [], lost: [], taken: [] }
      steps.push(step)
    }
    const count = taken.get(e.node_id) ?? 0
    if (e.allocated) {
      if (count === 0) step.gained.push(e)
      taken.set(e.node_id, count + 1)
    } else if (count > 0) {
      if (count === 1) {
        taken.delete(e.node_id)
        step.lost.push(e)
      } else taken.set(e.node_id, count - 1)
    }
    step.taken = [...taken.keys()]
  }
  return steps
}

/** Removed passives, newest first: each one cost a refund point or gold in game. */
export function respecs(steps: LevelStep[]) {
  return steps.flatMap((s) => s.lost).reverse()
}
