/**
 * A plan another page asks the Skill Tree to load, such as a build guide's passives.
 * The Skill Tree takes it once its data is loaded and clears it.
 */
export type PlanRequest = {
  label: string
  /** Node `id`s as the build file and the log write them. */
  ids: string[]
  className: string | null
  ascendancy: string | null
  /** Node id to weapon set (1 or 2) for passives that only count with that set. */
  weaponSets: Record<string, number>
}

export const treePlan = $state<{ request: PlanRequest | null }>({ request: null })
