// Wrap the official tree export as a JS file so tree-viewer.html works from file://
// (browsers block fetch() of local JSON). Usage: npm run tree-data [version]
import { readFileSync, writeFileSync } from 'node:fs'
import { dirname, join } from 'node:path'
import { fileURLToPath } from 'node:url'

const here = dirname(fileURLToPath(import.meta.url))
const version = process.argv[2] ?? '1.0.0'
const json = readFileSync(join(here, 'data', version, 'data.json'), 'utf8')
JSON.parse(json) // fail loudly on a broken download
writeFileSync(join(here, 'tree-data.js'), `window.TREE_DATA = ${json};\n`)
console.log(`tree-data.js written from data/${version}/data.json`)
