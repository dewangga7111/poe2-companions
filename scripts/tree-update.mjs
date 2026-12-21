// Download the official passive tree export from GGG for a release tag.
// Usage: npm run tree-update -- <tag>      e.g. npm run tree-update -- 1.0.0
// Writes ui/public/tree/<tag>/data.json. Update TREE_VERSION in ui/src/lib/tree/model.ts after.
import { mkdirSync, writeFileSync } from 'node:fs'
import { dirname, join } from 'node:path'
import { fileURLToPath } from 'node:url'

const tag = process.argv[2]
if (!tag || !/^[\w.-]+$/.test(tag)) {
  console.error('usage: npm run tree-update -- <release tag, e.g. 1.0.0>')
  process.exit(1)
}
const url = `https://raw.githubusercontent.com/grindinggear/poe2-skilltree-export/${tag}/data.json`
const res = await fetch(url)
if (!res.ok) {
  console.error(`download failed: ${res.status} ${url}`)
  process.exit(1)
}
const text = await res.text()
const data = JSON.parse(text)
if (!data.nodes || !data.groups) throw new Error('unexpected tree format: no nodes/groups')

const root = join(dirname(fileURLToPath(import.meta.url)), '..')
const dir = join(root, 'ui', 'public', 'tree', tag)
mkdirSync(dir, { recursive: true })
writeFileSync(join(dir, 'data.json'), text)
console.log(`saved ${Object.keys(data.nodes).length} nodes to ui/public/tree/${tag}/data.json`)
