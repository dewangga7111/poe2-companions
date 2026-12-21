/**
 * What the Skill Tree marks as "taken": the passives of the game log by default,
 * or a set another page sends, such as a level from the timeline or an account character.
 */
export type TreeSource = {
  label: string
  /** Node `id`s as the log writes them. */
  ids?: string[]
  /** Node hashes (keys in the tree export), as the account API and PoB use. */
  keys?: string[]
  className?: string | null
}

export const treeCompare = $state<{ source: TreeSource | null }>({ source: null })
