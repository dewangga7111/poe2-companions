// Wrap the official tree export as a JS file so tree-viewer.html works from file://
// (browsers block fetch() of local JSON). Usage: npm run tree-data [version]
// The data lives in ui/public/tree/<version>/data.json, shared with the app.
import { readFileSync, writeFileSync } from 'node:fs'
import { dirname, join } from 'node:path'
import { fileURLToPath } from 'node:url'

const here = dirname(fileURLToPath(import.meta.url))
const version = process.argv[2] ?? '1.0.0'
const json = readFileSync(join(here, '..', 'ui', 'public', 'tree', version, 'data.json'), 'utf8')
JSON.parse(json) // fail loudly on a broken download
writeFileSync(join(here, 'tree-data.js'), `window.TREE_DATA = ${json};\n`)
console.log(`tree-data.js written from ui/public/tree/${version}/data.json`)
