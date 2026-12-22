// Canvas 2D renderer for the passive tree.
import type { Edge, TreeModel, TreeNode } from './model'

export type View = {
  /** CSS pixels per tree unit. */
  scale: number
  ox: number
  oy: number
  width: number
  height: number
  dpr: number
}

export type Highlight = {
  allocated: ReadonlySet<string>
  preview: ReadonlySet<string>
  matches: ReadonlySet<string>
  /** Nodes the game log says the character has taken. */
  fromLog: ReadonlySet<string>
  hover: TreeNode | null
  showAscendancy: boolean
  /** Attribute picked on an allocated attribute node. */
  attributes?: Readonly<Record<string, Attr>>
  /** Weapon set (1 or 2) of passives that only count with that set. */
  weaponSets?: Readonly<Record<string, number>>
  /** Node icons; drawn once nodes are big enough on screen. */
  icons?: Icons | null
}

type Frame = { x: number; y: number; w: number; h: number }
type Atlas = { image: CanvasImageSource; url: string; width: number; height: number; frames: Map<string, Frame> }
/** Lit icons for allocated nodes, dark ones for the rest. */
export type Icons = { active: Atlas; inactive: Atlas }

async function loadAtlas(base: string, name: string): Promise<Atlas> {
  const meta = await fetch(`${base}/${name}.json`).then((r) => {
    if (!r.ok) throw new Error(`${name}.json: HTTP ${r.status}`)
    return r.json() as Promise<{ frames: Record<string, { frame: Frame }> }>
  })
  const image = new Image()
  const url = `${base}/${name}.webp`
  image.src = url
  await image.decode()
  const frames = new Map<string, Frame>()
  // keys look like `notableActive:Art/2DArt/...png`; keep the first per art path and size
  for (const [key, f] of Object.entries(meta.frames)) {
    const [kind, path] = [key.slice(0, key.indexOf(':')), key.slice(key.indexOf(':') + 1)]
    const size = kind.startsWith('keystone') ? 'keystone' : kind.startsWith('notable') ? 'notable' : 'normal'
    frames.set(`${size}:${path}`, f.frame)
    if (!frames.has(path)) frames.set(path, f.frame)
  }
  return { image, url, width: image.naturalWidth, height: image.naturalHeight, frames }
}

/** Icon atlases of the official export; null when they cannot be loaded (circles stay). */
export async function loadIcons(version: string, base = '/tree'): Promise<Icons | null> {
  try {
    const dir = `${base}/${version}/assets`
    const [active, inactive] = await Promise.all([loadAtlas(dir, 'skills'), loadAtlas(dir, 'skills-disabled')])
    return { active, inactive }
  } catch {
    return null
  }
}

/** CSS that shows a node's icon from the atlas as a `px`-wide box, or null without one. */
export function iconCss(atlas: Atlas, n: Pick<TreeNode, 'icon' | 'kind'>, px: number): string | null {
  const f = iconFrame(atlas, n)
  if (!f) return null
  const s = px / f.w
  return [
    `width:${px}px`,
    `height:${Math.round(f.h * s)}px`,
    `background-image:url("${atlas.url}")`,
    `background-position:${-f.x * s}px ${-f.y * s}px`,
    `background-size:${atlas.width * s}px ${atlas.height * s}px`,
  ].join(';')
}

function iconFrame(atlas: Pick<Atlas, 'frames'>, n: Pick<TreeNode, 'icon' | 'kind'>): Frame | undefined {
  if (!n.icon) return undefined
  const size = n.kind === 'keystone' ? 'keystone' : n.kind === 'notable' ? 'notable' : 'normal'
  return atlas.frames.get(`${size}:${n.icon}`) ?? atlas.frames.get(n.icon)
}

/** Nodes smaller than this on screen (radius, px) stay plain circles. */
const ICON_MIN_R = 7

export type Attr = 'str' | 'dex' | 'int'

const COLOR = {
  bg: '#0b0a09',
  edge: '#5c5243',
  edgeLog: '#3f9e7b',
  edgePreview: '#7fd07f',
  edgeAlloc: '#e9cf7a',
  normal: '#8a7f6c',
  notable: '#d4a94a',
  keystone: '#e2643c',
  jewel: '#4fb3c9',
  mastery: '#5d564a',
  start: '#c9b48a',
  ascStart: '#b48ae0',
  ascendancy: '#7a5aa0',
  allocated: '#f6e7b0',
  preview: '#9be59b',
  match: '#3ee0ff',
  log: '#52d1a0',
  set1: '#e0894a',
  set2: '#8fa3ff',
}

export const toScreen = (v: View, x: number, y: number): [number, number] => [
  x * v.scale + v.ox,
  y * v.scale + v.oy,
]

export const toTree = (v: View, sx: number, sy: number): [number, number] => [
  (sx - v.ox) / v.scale,
  (sy - v.oy) / v.scale,
]

export const visible = (n: TreeNode, h: Pick<Highlight, 'showAscendancy'>) =>
  h.showAscendancy || !n.ascendancyId

function edgePath(ctx: CanvasRenderingContext2D, v: View, e: Edge) {
  const [ax, ay] = toScreen(v, e.a.x, e.a.y)
  const [bx, by] = toScreen(v, e.b.x, e.b.y)
  ctx.moveTo(ax, ay)
  if (!e.arc) {
    ctx.lineTo(bx, by)
    return
  }
  const [cx, cy] = toScreen(v, e.arc.x, e.arc.y)
  const r = Math.hypot(ax - cx, ay - cy)
  const start = Math.atan2(ay - cy, ax - cx)
  let d = Math.atan2(by - cy, bx - cx) - start
  // take the short way round the orbit
  while (d > Math.PI) d -= 2 * Math.PI
  while (d < -Math.PI) d += 2 * Math.PI
  ctx.arc(cx, cy, r, start, start + d, d < 0)
}

export function draw(ctx: CanvasRenderingContext2D, model: TreeModel, v: View, h: Highlight) {
  ctx.setTransform(v.dpr, 0, 0, v.dpr, 0, 0)
  ctx.fillStyle = COLOR.bg
  ctx.fillRect(0, 0, v.width, v.height)

  const lineWidth = Math.max(1.5, 14 * v.scale)
  const base: Edge[] = []
  const logged: Edge[] = []
  // the log never lists the class start, but the taken path begins there
  const inLog = (n: TreeNode) =>
    h.fromLog.has(n.key) || n.kind === 'start' || n.kind === 'ascStart'
  const preview: Edge[] = []
  const alloc: Edge[] = []
  for (const e of model.edges) {
    if (!visible(e.a, h) || !visible(e.b, h)) continue
    const ia = h.allocated.has(e.a.key)
    const ib = h.allocated.has(e.b.key)
    if (ia && ib) alloc.push(e)
    else if ((ia || h.preview.has(e.a.key)) && (ib || h.preview.has(e.b.key))) preview.push(e)
    else if (inLog(e.a) && inLog(e.b) && (h.fromLog.has(e.a.key) || h.fromLog.has(e.b.key)))
      logged.push(e)
    else base.push(e)
  }
  const stroke = (list: Edge[], color: string, width: number) => {
    if (list.length === 0) return
    ctx.beginPath()
    for (const e of list) edgePath(ctx, v, e)
    ctx.strokeStyle = color
    ctx.lineWidth = width
    ctx.stroke()
  }
  stroke(base, COLOR.edge, lineWidth)
  stroke(logged, COLOR.edgeLog, lineWidth * 1.4)
  stroke(preview, COLOR.edgePreview, lineWidth * 1.4)
  stroke(alloc, COLOR.edgeAlloc, lineWidth * 1.6)

  for (const n of model.nodes.values()) {
    if (!visible(n, h)) continue
    const [x, y] = toScreen(v, n.x, n.y)
    const r = Math.max(1.5, n.r * v.scale)
    if (x < -r - 20 || y < -r - 20 || x > v.width + r + 20 || y > v.height + r + 20) continue

    let fill: string =
      n.ascendancyId && n.kind !== 'ascStart' ? COLOR.ascendancy : COLOR[n.kind]
    if (h.allocated.has(n.key)) fill = COLOR.allocated
    else if (h.preview.has(n.key)) fill = COLOR.preview

    ctx.beginPath()
    if (n.kind === 'jewel') {
      ctx.moveTo(x, y - r)
      ctx.lineTo(x + r, y)
      ctx.lineTo(x, y + r)
      ctx.lineTo(x - r, y)
      ctx.closePath()
    } else {
      ctx.arc(x, y, r, 0, Math.PI * 2)
    }
    ctx.globalAlpha = n.kind === 'mastery' && !h.allocated.has(n.key) ? 0.5 : 1
    ctx.fillStyle = fill
    ctx.fill()
    ctx.globalAlpha = 1

    // the icon sits inside the state-coloured disc, which stays visible as a rim
    const taken = h.allocated.has(n.key)
    const atlas = h.icons && r >= ICON_MIN_R ? (taken ? h.icons.active : h.icons.inactive) : null
    const frame = atlas && n.kind !== 'jewel' ? iconFrame(atlas, n) : undefined
    if (atlas && frame) {
      const ir = r * 0.82
      ctx.save()
      ctx.beginPath()
      ctx.arc(x, y, ir, 0, Math.PI * 2)
      ctx.clip()
      ctx.drawImage(atlas.image, frame.x, frame.y, frame.w, frame.h, x - ir, y - ir, ir * 2, ir * 2)
      ctx.restore()
    }
    if (n.kind === 'keystone' || n.kind === 'notable' || n.kind === 'start') {
      ctx.lineWidth = Math.max(1, 5 * v.scale)
      ctx.strokeStyle = '#000'
      ctx.stroke()
    }

    const ring = (color: string, gap: number, width: number) => {
      ctx.beginPath()
      ctx.arc(x, y, r + gap, 0, Math.PI * 2)
      ctx.strokeStyle = color
      ctx.lineWidth = width
      ctx.stroke()
    }
    if (h.fromLog.has(n.key)) ring(COLOR.log, Math.max(2, 10 * v.scale), 2)
    if (h.matches.has(n.key)) ring(COLOR.match, Math.max(4, 22 * v.scale), 2)
    if (n === h.hover) ring('#fff', 3, 2)

    const attr = n.isAttribute ? h.attributes?.[n.key] : undefined
    if (attr && h.allocated.has(n.key) && r >= 5) {
      ctx.fillStyle = '#1a140c'
      ctx.font = `bold ${Math.round(r * 1.2)}px system-ui, sans-serif`
      ctx.textAlign = 'center'
      ctx.textBaseline = 'middle'
      ctx.fillText(attr === 'str' ? 'S' : attr === 'dex' ? 'D' : 'I', x, y + 0.5)
    }

    const set = h.weaponSets?.[n.key]
    if (set && h.allocated.has(n.key)) {
      // badge on the upper right; the number once there is room for it
      const br = Math.max(3, r * 0.45)
      const bx = x + r * 0.75
      const by = y - r * 0.75
      ctx.beginPath()
      ctx.arc(bx, by, br, 0, Math.PI * 2)
      ctx.fillStyle = set === 1 ? COLOR.set1 : COLOR.set2
      ctx.fill()
      if (br >= 5) {
        ctx.fillStyle = '#1a140c'
        ctx.font = `bold ${Math.round(br * 1.4)}px system-ui, sans-serif`
        ctx.textAlign = 'center'
        ctx.textBaseline = 'middle'
        ctx.fillText(String(set), bx, by + 0.5)
      }
    }
  }

  drawLabels(ctx, model, v, h)
}

function drawLabels(ctx: CanvasRenderingContext2D, model: TreeModel, v: View, h: Highlight) {
  ctx.textAlign = 'center'
  ctx.fillStyle = '#e8dcc4'
  for (const n of model.nodes.values()) {
    if (!visible(n, h)) continue
    const big = n.kind === 'start' || n.kind === 'ascStart'
    const show =
      big || (n.kind === 'keystone' && v.scale > 0.05) || (n.kind === 'notable' && v.scale > 0.16)
    if (!show) continue
    const [x, y] = toScreen(v, n.x, n.y)
    if (x < 0 || y < 0 || x > v.width || y > v.height) continue
    ctx.font = big ? '600 12px Segoe UI' : '11px Segoe UI'
    if (n.kind === 'start') {
      // class starts sit close together: push the label outward from the centre
      const len = Math.hypot(n.x, n.y) || 1
      const push = Math.max(40, n.r * v.scale + 30)
      ctx.fillText(model.startLabel(n), x + (n.x / len) * push, y + (n.y / len) * push + 4)
    } else {
      ctx.fillText(n.name, x, y - Math.max(8, n.r * v.scale + 6))
    }
  }
}

/** Node under a screen point, or null. */
export function pick(
  model: TreeModel,
  v: View,
  h: Pick<Highlight, 'showAscendancy'>,
  sx: number,
  sy: number,
): TreeNode | null {
  let best: TreeNode | null = null
  let bestDist = Infinity
  for (const n of model.nodes.values()) {
    if (!visible(n, h)) continue
    const [x, y] = toScreen(v, n.x, n.y)
    const d = Math.hypot(x - sx, y - sy)
    if (d < Math.max(6, n.r * v.scale) && d < bestDist) {
      best = n
      bestDist = d
    }
  }
  return best
}

/** View that fits all visible nodes into the given box. */
export function fitView(
  model: TreeModel,
  h: Pick<Highlight, 'showAscendancy'>,
  width: number,
  height: number,
  dpr: number,
): View {
  let x0 = Infinity
  let y0 = Infinity
  let x1 = -Infinity
  let y1 = -Infinity
  for (const n of model.nodes.values()) {
    if (!visible(n, h)) continue
    x0 = Math.min(x0, n.x)
    y0 = Math.min(y0, n.y)
    x1 = Math.max(x1, n.x)
    y1 = Math.max(y1, n.y)
  }
  const scale = Math.min(width / (x1 - x0), height / (y1 - y0)) * 0.95
  return {
    scale,
    ox: width / 2 - ((x0 + x1) / 2) * scale,
    oy: height / 2 - ((y0 + y1) / 2) * scale,
    width,
    height,
    dpr,
  }
}
