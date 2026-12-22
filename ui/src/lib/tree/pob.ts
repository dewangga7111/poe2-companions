// Path of Building 2 build codes: base64url(zlib(XML)), root element <PathOfBuilding2>.
// Format taken from PathOfBuilding-PoE2 (Classes/ImportTab.lua, Classes/PassiveSpec.lua).

export type PobSpec = {
  title: string
  /** Allocated node hashes (keys in the tree export's `nodes`). */
  nodes: string[]
  classId: number | null
  ascendClassId: number | null
  treeVersion: string | null
  /** Node hash -> weapon set (1 or 2) for weapon-set passives. */
  weaponSets: Record<string, number>
  /** Attribute nodes switched to one attribute. */
  attributes: { str: string[]; dex: string[]; int: string[] }
}

export type PobBuild = {
  className: string | null
  ascendClassName: string | null
  level: number | null
  specs: PobSpec[]
  /** Index into `specs` of the spec PoB had open. */
  activeSpec: number
}

const numbers = (s: string | null) => (s ? (s.match(/\d+/g) ?? []) : [])
const intOrNull = (s: string | null) => {
  const n = s === null ? NaN : Number.parseInt(s, 10)
  return Number.isFinite(n) ? n : null
}

/** Base64url (or plain base64) to bytes. Whitespace is ignored. */
function base64ToBytes(code: string): Uint8Array {
  const b64 = code.replace(/\s+/g, '').replace(/-/g, '+').replace(/_/g, '/')
  const padded = b64 + '='.repeat((4 - (b64.length % 4)) % 4)
  const bin = atob(padded)
  const bytes = new Uint8Array(bin.length)
  for (let i = 0; i < bin.length; i++) bytes[i] = bin.charCodeAt(i)
  return bytes
}

function bytesToBase64Url(bytes: Uint8Array): string {
  let bin = ''
  for (const b of bytes) bin += String.fromCharCode(b)
  return btoa(bin).replace(/\+/g, '-').replace(/\//g, '_')
}

async function pipe(bytes: Uint8Array, stream: CompressionStream | DecompressionStream) {
  const out = new Blob([bytes as BlobPart]).stream().pipeThrough(stream)
  return new Uint8Array(await new Response(out).arrayBuffer())
}

/** Build code -> XML text. Throws with a readable message on bad input. */
export async function decodePobCode(code: string): Promise<string> {
  let bytes: Uint8Array
  try {
    bytes = base64ToBytes(code)
  } catch {
    throw new Error('Bukan PoB code yang valid (base64 rusak).')
  }
  try {
    // "deflate" in the Compression Streams API is the zlib format PoB uses
    return new TextDecoder().decode(await pipe(bytes, new DecompressionStream('deflate')))
  } catch {
    throw new Error('Bukan PoB code yang valid (gagal decompress).')
  }
}

/** XML text -> build code. Used by tests and for a future export. */
export async function encodePobCode(xml: string): Promise<string> {
  return bytesToBase64Url(await pipe(new TextEncoder().encode(xml), new CompressionStream('deflate')))
}

export function parsePobXml(xml: string): PobBuild {
  const doc = new DOMParser().parseFromString(xml, 'application/xml')
  const root = doc.documentElement
  if (!root || root.nodeName === 'parsererror' || doc.getElementsByTagName('parsererror').length) {
    throw new Error('XML build rusak.')
  }
  if (root.nodeName !== 'PathOfBuilding2') {
    throw new Error(
      root.nodeName === 'PathOfBuilding'
        ? 'Ini build PoE1, bukan PoE2.'
        : `Root XML tidak dikenal: <${root.nodeName}>`,
    )
  }

  const build = root.getElementsByTagName('Build')[0]
  const tree = root.getElementsByTagName('Tree')[0]
  const specs: PobSpec[] = []
  for (const spec of Array.from(tree?.getElementsByTagName('Spec') ?? [])) {
    const weaponSets: Record<string, number> = {}
    const attributes = { str: [] as string[], dex: [] as string[], int: [] as string[] }
    for (const child of Array.from(spec.children)) {
      const set = /^WeaponSet(\d)$/.exec(child.nodeName)
      if (set) for (const n of numbers(child.getAttribute('nodes'))) weaponSets[n] = Number(set[1])
      if (child.nodeName === 'Overrides') {
        for (const o of Array.from(child.getElementsByTagName('AttributeOverride'))) {
          attributes.str.push(...numbers(o.getAttribute('strNodes')))
          attributes.dex.push(...numbers(o.getAttribute('dexNodes')))
          attributes.int.push(...numbers(o.getAttribute('intNodes')))
        }
      }
    }
    specs.push({
      title: spec.getAttribute('title') || `Tree ${specs.length + 1}`,
      nodes: numbers(spec.getAttribute('nodes')),
      classId: intOrNull(spec.getAttribute('classId')),
      ascendClassId: intOrNull(spec.getAttribute('ascendClassId')),
      treeVersion: spec.getAttribute('treeVersion'),
      weaponSets,
      attributes,
    })
  }
  if (specs.length === 0) throw new Error('Build tidak punya passive tree (<Spec>).')

  const active = intOrNull(tree?.getAttribute('activeSpec') ?? null)
  return {
    className: build?.getAttribute('className') || null,
    ascendClassName: build?.getAttribute('ascendClassName') || null,
    level: intOrNull(build?.getAttribute('level') ?? null),
    specs,
    // PoB stores activeSpec 1-based
    activeSpec: active && active >= 1 && active <= specs.length ? active - 1 : 0,
  }
}

/** A pasted value is a share link rather than a code. */
export const isLink = (text: string) => /^https?:\/\//i.test(text.trim())

export type PobExport = {
  title: string
  className: string
  /** Index of the class in the tree export; PoB2 uses the same 0-based order. */
  classId: number
  level: number | null
  /** Tree version as in the export, such as `1.0.0`; PoB writes `1_0`. */
  treeVersion: string
  /** Node hashes, the class start included. */
  nodes: string[]
  /** 1-based ascendancy slot and its name. */
  ascendancy?: { index: number; name: string } | null
  /** Attribute picked per attribute node hash. */
  attributes?: Record<string, 'str' | 'dex' | 'int'>
}

const attr = (v: string) =>
  v.replace(/&/g, '&amp;').replace(/"/g, '&quot;').replace(/</g, '&lt;').replace(/>/g, '&gt;')

/** A minimal build with one tree spec, enough for PoB2 to import the tree. */
export function buildPobXml(b: PobExport): string {
  const version = b.treeVersion.split('.').slice(0, 2).join('_')
  const asc = b.ascendancy ?? null
  const picked = (a: 'str' | 'dex' | 'int') =>
    Object.entries(b.attributes ?? {})
      .filter(([k, v]) => v === a && b.nodes.includes(k))
      .map(([k]) => k)
      .join(',')
  const spec = `\t\t<Spec title="${attr(b.title)}" treeVersion="${version}" classId="${b.classId}" ascendClassId="${asc?.index ?? 0}" nodes="${b.nodes.join(',')}"`
  const overrides = Object.keys(b.attributes ?? {}).length
    ? [
        `${spec}>`,
        '\t\t\t<Overrides>',
        `\t\t\t\t<AttributeOverride strNodes="${picked('str')}" dexNodes="${picked('dex')}" intNodes="${picked('int')}"/>`,
        '\t\t\t</Overrides>',
        '\t\t</Spec>',
      ]
    : [`${spec}/>`]
  return [
    '<?xml version="1.0" encoding="UTF-8"?>',
    '<PathOfBuilding2>',
    `\t<Build level="${b.level ?? 1}" className="${attr(b.className)}" ascendClassName="${attr(asc?.name ?? 'None')}" mainSocketGroup="1"/>`,
    '\t<Tree activeSpec="1">',
    ...overrides,
    '\t</Tree>',
    '</PathOfBuilding2>',
    '',
  ].join('\n')
}

export const exportPobCode = (b: PobExport) => encodePobCode(buildPobXml(b))
