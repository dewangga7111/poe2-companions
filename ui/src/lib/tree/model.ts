// Passive tree data from GGG's official export (grindinggear/poe2-skilltree-export).
// Loads ui/public/tree/<version>/data.json, builds the graph and does pathing.

export const TREE_VERSION = '1.0.0'

type RawConnection = { to: string; orbit: number; orbitX?: number; orbitY?: number }

type RawNode = {
  id?: string
  name?: string
  stats?: string[]
  flavourText?: string[]
  icon?: string
  x?: number
  y?: number
  out: string[]
  in: string[]
  connections?: RawConnection[]
  ascendancyId?: string
  classStartIndex?: number[]
  isAscendancyStart?: boolean
  isKeystone?: boolean
  isNotable?: boolean
  isJewelSocket?: boolean
  isMastery?: boolean
  isGenericAttribute?: boolean
  isMultipleChoiceOption?: boolean
  hideConnection?: boolean
  unlockConstraint?: unknown
}

type RawTree = {
  classes: { name: string; ascendancies: ({ name?: string } | null)[] }[]
  nodes: Record<string, RawNode>
}

export type NodeKind =
  | 'start'
  | 'ascStart'
  | 'keystone'
  | 'jewel'
  | 'mastery'
  | 'notable'
  | 'normal'

export type TreeNode = {
  /** Numeric skill hash as a string: the key in the export's `nodes` object. */
  key: string
  /** Text id, such as `attack_speed25`. The game log uses this one. */
  id: string
  name: string
  stats: string[]
  flavour: string | null
  /** Art path, the key into the icon atlas (`assets/skills.json`). */
  icon: string | null
  x: number
  y: number
  kind: NodeKind
  /** Radius in tree units. */
  r: number
  adj: Set<string>
  ascendancyId: string | null
  classStartIndex: number[] | null
  isAttribute: boolean
  /** Can be part of a path (not another class's start, not a locked or choice node). */
  pathable: boolean
}

export type Edge = {
  a: TreeNode
  b: TreeNode
  /** Arc centre when the connection follows an orbit. */
  arc: { x: number; y: number } | null
}

/** `id` is the nodes' `ascendancyId`, such as `Ranger3`; `index` is its 1-based slot (PoB `ascendClassId`). */
export type Ascendancy = { id: string; name: string; index: number }

export type TreeClass = { index: number; name: string; ascendancies: string[]; ascendancyList: Ascendancy[] }

const RADIUS: Record<NodeKind, number> = {
  start: 70,
  ascStart: 45,
  keystone: 62,
  jewel: 38,
  mastery: 44,
  notable: 42,
  normal: 26,
}

/** `[Hit|Hits] against [Fire]` -> `Hits against Fire` */
export const cleanStat = (s: string) => s.replace(/\[([^\]|]*\|)?([^\]]*)\]/g, '$2')

function kindOf(n: RawNode): NodeKind {
  if (n.classStartIndex) return 'start'
  if (n.isAscendancyStart) return 'ascStart'
  if (n.isKeystone) return 'keystone'
  if (n.isJewelSocket) return 'jewel'
  if (n.isMastery) return 'mastery'
  if (n.isNotable) return 'notable'
  return 'normal'
}

export class TreeModel {
  readonly nodes = new Map<string, TreeNode>()
  readonly byId = new Map<string, TreeNode>()
  readonly edges: Edge[] = []
  readonly classes: TreeClass[]

  constructor(raw: RawTree) {
    this.classes = raw.classes.map((c, index) => ({
      index,
      name: c.name,
      ascendancies: c.ascendancies.flatMap((a) => (a?.name ? [a.name] : [])),
      // empty slots keep their number: `Ranger3` is the third slot even when the second is empty
      ascendancyList: c.ascendancies.flatMap((a, i) =>
        a?.name ? [{ id: `${c.name}${i + 1}`, name: a.name, index: i + 1 }] : [],
      ),
    }))

    for (const [key, n] of Object.entries(raw.nodes)) {
      if (n.x === undefined || n.y === undefined) continue // the virtual "root"
      const kind = kindOf(n)
      this.nodes.set(key, {
        key,
        id: n.id ?? key,
        name: cleanStat(n.name ?? ''),
        stats: (n.stats ?? []).map(cleanStat),
        flavour: n.flavourText?.join(' ') ?? null,
        icon: n.icon ?? null,
        x: n.x,
        y: n.y,
        kind,
        r: RADIUS[kind],
        adj: new Set(),
        ascendancyId: n.ascendancyId ?? null,
        classStartIndex: n.classStartIndex ?? null,
        isAttribute: !!n.isGenericAttribute,
        pathable: !n.unlockConstraint && !n.isMultipleChoiceOption,
      })
    }

    const seen = new Set<string>()
    for (const [key, n] of Object.entries(raw.nodes)) {
      const a = this.nodes.get(key)
      if (!a) continue
      const arcs = new Map((n.connections ?? []).map((c) => [c.to, c]))
      for (const to of n.out) {
        const b = this.nodes.get(to)
        if (!b || a.ascendancyId !== b.ascendancyId) continue
        const edgeKey = key < to ? `${key}-${to}` : `${to}-${key}`
        if (seen.has(edgeKey)) continue
        seen.add(edgeKey)
        a.adj.add(to)
        b.adj.add(key)
        if (n.hideConnection || raw.nodes[to]?.hideConnection) continue
        const c = arcs.get(to)
        const arc =
          c && c.orbit !== 0 && c.orbitX !== undefined && c.orbitY !== undefined
            ? { x: c.orbitX, y: c.orbitY }
            : null
        this.edges.push({ a, b, arc })
      }
    }

    // Nodes with no connection (special sockets, jewel-granted notables) are not
    // part of the tree that can be walked.
    for (const [key, n] of this.nodes) {
      if (n.adj.size === 0) this.nodes.delete(key)
      else this.byId.set(n.id, n)
    }
  }

  static async load(version = TREE_VERSION, base = '/tree'): Promise<TreeModel> {
    const res = await fetch(`${base}/${version}/data.json`)
    if (!res.ok) throw new Error(`tree data ${version}: HTTP ${res.status}`)
    return new TreeModel(await res.json())
  }

  /** Start node shared by a class and its sibling (e.g. Marauder / Warrior). */
  startFor(classIndex: number): TreeNode | undefined {
    for (const n of this.nodes.values()) {
      if (n.classStartIndex?.includes(classIndex)) return n
    }
    return undefined
  }

  ascendancy(id: string | null): Ascendancy | undefined {
    if (!id) return undefined
    for (const c of this.classes) {
      const a = c.ascendancyList.find((x) => x.id === id)
      if (a) return a
    }
    return undefined
  }

  ascStartFor(ascendancyId: string): TreeNode | undefined {
    for (const n of this.nodes.values()) {
      if (n.kind === 'ascStart' && n.ascendancyId === ascendancyId) return n
    }
    return undefined
  }

  /**
   * Path inside one ascendancy from its start (always counted as taken) to `target`.
   * Returns the keys to add, target first; the start is never part of it.
   */
  ascPathTo(allocated: ReadonlySet<string>, target: TreeNode): string[] {
    const asc = target.ascendancyId
    const start = asc ? this.ascStartFor(asc) : undefined
    if (!asc || !start || target === start || allocated.has(target.key) || !target.pathable) return []
    const prev = new Map<string, string | null>([[start.key, null]])
    const queue = [start.key]
    for (const key of allocated) {
      if (this.nodes.get(key)?.ascendancyId === asc && !prev.has(key)) {
        prev.set(key, null)
        queue.push(key)
      }
    }
    for (let i = 0; i < queue.length && !prev.has(target.key); i++) {
      for (const nb of this.nodes.get(queue[i])?.adj ?? []) {
        const n = this.nodes.get(nb)
        if (prev.has(nb) || !n || n.ascendancyId !== asc || !n.pathable) continue
        prev.set(nb, queue[i])
        queue.push(nb)
      }
    }
    if (!prev.has(target.key)) return []
    const path: string[] = []
    for (let k: string | null | undefined = target.key; k && k !== start.key && !allocated.has(k); k = prev.get(k)) {
      path.push(k)
    }
    return path
  }

  /** Remove an ascendancy node and whatever in that ascendancy no longer reaches its start. */
  withoutAscNode(allocated: ReadonlySet<string>, removed: string): Set<string> {
    const asc = this.nodes.get(removed)?.ascendancyId
    const start = asc ? this.ascStartFor(asc) : undefined
    if (!asc || !start) return new Set(allocated)
    const keep = new Set([start.key])
    const queue = [start.key]
    for (let i = 0; i < queue.length; i++) {
      for (const nb of this.nodes.get(queue[i])?.adj ?? []) {
        if (nb !== removed && allocated.has(nb) && !keep.has(nb)) {
          keep.add(nb)
          queue.push(nb)
        }
      }
    }
    return new Set(
      [...allocated].filter((k) => this.nodes.get(k)?.ascendancyId !== asc || keep.has(k)),
    )
  }

  /** Class index for a base class or ascendancy name, as the log prints it. */
  classIndexByName(name: string): number | undefined {
    const lower = name.toLowerCase()
    return this.classes.find(
      (c) => c.name.toLowerCase() === lower || c.ascendancies.some((a) => a.toLowerCase() === lower),
    )?.index
  }

  startLabel(n: TreeNode): string {
    return (n.classStartIndex ?? []).map((i) => this.classes[i]?.name).join(' / ')
  }

  private walkable(n: TreeNode | undefined, start: TreeNode): n is TreeNode {
    if (!n || !n.pathable || n.ascendancyId) return false
    return n.kind !== 'start' || n === start
  }

  /**
   * Shortest path (fewest new nodes) from the allocated set to `target`.
   * Returns the keys to add, target first; empty when unreachable or already taken.
   * Main tree only: ascendancy nodes are not pathed.
   */
  pathTo(allocated: ReadonlySet<string>, start: TreeNode, target: TreeNode): string[] {
    if (allocated.has(target.key) || !this.walkable(target, start)) return []
    const prev = new Map<string, string | null>()
    const queue: string[] = []
    for (const key of allocated) {
      prev.set(key, null)
      queue.push(key)
    }
    for (let i = 0; i < queue.length; i++) {
      const key = queue[i]
      if (key === target.key) break
      for (const nb of this.nodes.get(key)?.adj ?? []) {
        if (prev.has(nb) || !this.walkable(this.nodes.get(nb), start)) continue
        prev.set(nb, key)
        queue.push(nb)
      }
    }
    if (!prev.has(target.key)) return []
    const path: string[] = []
    for (let k: string | null | undefined = target.key; k && !allocated.has(k); k = prev.get(k)) {
      path.push(k)
    }
    return path
  }

  /** Allocated nodes still connected to the start after removing `removed`. */
  withoutNode(allocated: ReadonlySet<string>, start: TreeNode, removed: string): Set<string> {
    if (removed === start.key) return new Set(allocated)
    const keep = new Set([start.key])
    const queue = [start.key]
    for (let i = 0; i < queue.length; i++) {
      for (const nb of this.nodes.get(queue[i])?.adj ?? []) {
        if (nb !== removed && allocated.has(nb) && !keep.has(nb)) {
          keep.add(nb)
          queue.push(nb)
        }
      }
    }
    return keep
  }

  /**
   * Turn an imported node list (e.g. from a PoB code) into a plan: the class start
   * plus every known node. The class comes from `className` when given, else from
   * the start node the list touches.
   */
  planFromNodes(
    keys: Iterable<string>,
    className?: string | null,
  ): { classIndex: number; start: TreeNode; allocated: Set<string>; unknown: number } | null {
    const known = new Set<string>()
    let unknown = 0
    for (const k of keys) {
      if (this.nodes.has(k)) known.add(k)
      else unknown++
    }
    let classIndex = className ? this.classIndexByName(className) : undefined
    let start = classIndex !== undefined ? this.startFor(classIndex) : undefined
    if (!start) {
      // A plan can pass next to other class starts, so pick the start that reaches
      // the most imported nodes, not just any start touching one.
      let best = 0
      for (const n of this.nodes.values()) {
        if (n.kind !== 'start') continue
        const reach = this.reachable(n, known)
        if (reach > best) {
          best = reach
          start = n
        }
      }
      classIndex = start?.classStartIndex?.[0]
    }
    if (!start || classIndex === undefined) return null
    known.add(start.key)
    return { classIndex, start, allocated: known, unknown }
  }

  /** How many of `keys` connect to `from` through `keys` only. */
  private reachable(from: TreeNode, keys: ReadonlySet<string>): number {
    const seen = new Set<string>()
    const queue = [from.key]
    for (let i = 0; i < queue.length; i++) {
      for (const nb of this.nodes.get(queue[i])?.adj ?? []) {
        if (keys.has(nb) && !seen.has(nb)) {
          seen.add(nb)
          queue.push(nb)
        }
      }
    }
    return seen.size
  }

  search(query: string): Set<string> {
    const q = query.trim().toLowerCase()
    const hits = new Set<string>()
    if (q.length < 2) return hits
    for (const n of this.nodes.values()) {
      if (n.name.toLowerCase().includes(q) || n.stats.some((s) => s.toLowerCase().includes(q))) {
        hits.add(n.key)
      }
    }
    return hits
  }

  /** Stat lines of the given nodes with how often each occurs, most frequent first. */
  statSummary(
    keys: Iterable<string>,
    attributes: Readonly<Record<string, 'str' | 'dex' | 'int'>> = {},
  ): { text: string; count: number }[] {
    const counts = new Map<string, number>()
    for (const key of keys) {
      const n = this.nodes.get(key)
      if (!n) continue
      const pick = attributes[key]
      const named = { str: 'Strength', dex: 'Dexterity', int: 'Intelligence' }
      const lines = n.isAttribute ? [pick ? `+5 to ${named[pick]}` : '+5 to any Attribute'] : n.stats
      for (const s of lines) counts.set(s, (counts.get(s) ?? 0) + 1)
    }
    return [...counts.entries()]
      .map(([text, count]) => ({ text, count }))
      .sort((a, b) => b.count - a.count)
  }
}
