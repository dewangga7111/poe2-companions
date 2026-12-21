/// <reference types="node" />
import { readFileSync } from 'node:fs'
import { fileURLToPath } from 'node:url'
import { beforeAll, describe, expect, it } from 'vitest'
import { TREE_VERSION, TreeModel } from './model'

let model: TreeModel

beforeAll(() => {
  const url = new URL(`../../../public/tree/${TREE_VERSION}/data.json`, import.meta.url)
  model = new TreeModel(JSON.parse(readFileSync(fileURLToPath(url), 'utf8')))
})

describe('TreeModel on the official export', () => {
  it('loads the tree and indexes text ids', () => {
    expect(model.classes.map((c) => c.name)).toContain('Duelist')
    expect(model.nodes.size).toBeGreaterThan(4000)
    expect(model.byId.get('attack_speed25')?.key).toBe('10364')
  })

  it('maps class and ascendancy names to class indices', () => {
    expect(model.classIndexByName('duelist')).toBe(3)
    expect(model.classIndexByName('Deadeye')).toBe(model.classIndexByName('Ranger'))
    expect(model.classIndexByName('Nope')).toBeUndefined()
  })

  it('paths from the class start and never through another start', () => {
    const start = model.startFor(3)!
    const target = model.byId.get('attack_speed25')!
    const path = model.pathTo(new Set([start.key]), start, target)
    expect(path[0]).toBe(target.key)
    expect(path.length).toBeGreaterThan(0)
    for (const key of path) expect(model.nodes.get(key)!.kind).not.toBe('start')
    // every step is connected to the previous one or to the start
    const chain = [...path].reverse()
    expect(model.nodes.get(chain[0])!.adj.has(start.key)).toBe(true)
    for (let i = 1; i < chain.length; i++) {
      expect(model.nodes.get(chain[i])!.adj.has(chain[i - 1])).toBe(true)
    }
  })

  it('removing a node drops the branch behind it', () => {
    const start = model.startFor(3)!
    const target = model.byId.get('attack_speed25')!
    const path = model.pathTo(new Set([start.key]), start, target)
    const all = new Set([start.key, ...path])
    const middle = path[Math.floor(path.length / 2)]
    const kept = model.withoutNode(all, start, middle)
    expect(kept.has(target.key)).toBe(false)
    expect(kept.has(start.key)).toBe(true)
  })

  it('builds a plan from an imported node list, inferring the class', () => {
    const start = model.startFor(3)!
    // projectiles18 sits right next to the Duelist start and no other start
    const plan = model.planFromNodes([model.byId.get('projectiles18')!.key, '999999999'])!
    expect(plan.start.key).toBe(start.key)
    expect(plan.classIndex).toBe(3)
    expect(plan.unknown).toBe(1)
    expect(plan.allocated.size).toBe(2)
  })

  it('uses the class name when the node list touches two starts', () => {
    // a Duelist path to attack_speed25 ends next to the Shadow start: ambiguous on its own
    const start = model.startFor(3)!
    const path = model.pathTo(new Set([start.key]), start, model.byId.get('attack_speed25')!)
    const plan = model.planFromNodes(path, 'Duelist')!
    expect(plan.start.key).toBe(start.key)
    expect(plan.allocated.size).toBe(path.length + 1)
  })
})
