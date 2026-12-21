<script lang="ts">
  // One series of daily values as columns: one axis, a clean top tick, a hover tooltip.
  import type { DayStats } from './backend'

  let {
    title,
    days,
    value,
    format = (v: number) => String(v),
  }: {
    title: string
    days: DayStats[]
    value: (d: DayStats) => number
    format?: (v: number) => string
  } = $props()

  const W = 320
  const H = 120
  const PAD = { top: 8, right: 4, bottom: 18, left: 34 }
  const plotW = W - PAD.left - PAD.right
  const plotH = H - PAD.top - PAD.bottom

  const values = $derived(days.map(value))
  /** Round the axis top up to 1, 2 or 5 times a power of ten. */
  const top = $derived.by(() => {
    const max = Math.max(1, ...values)
    const p = 10 ** Math.floor(Math.log10(max))
    return [1, 2, 5, 10].map((m) => m * p).find((v) => v >= max)!
  })
  const band = $derived(plotW / Math.max(1, days.length))
  // a 2px surface gap between columns, never wider than 24px
  const barW = $derived(Math.max(1, Math.min(24, band - 2)))

  let hover = $state<number | null>(null)

  const x = (i: number) => PAD.left + i * band + (band - barW) / 2
  const h = (v: number) => (v / top) * plotH
  const short = (day: string) => `${+day.slice(8, 10)}/${+day.slice(5, 7)}`

  /** Path for a column with a 4px rounded top and a square base. */
  function column(i: number, v: number) {
    const hh = h(v)
    if (hh <= 0) return ''
    const r = Math.min(4, barW / 2, hh)
    const x0 = x(i)
    const y0 = PAD.top + plotH
    const y1 = y0 - hh
    return `M${x0},${y0} V${y1 + r} Q${x0},${y1} ${x0 + r},${y1} H${x0 + barW - r} Q${x0 + barW},${y1} ${x0 + barW},${y1 + r} V${y0} Z`
  }
</script>

<figure>
  <figcaption>{title}</figcaption>
  <div class="wrap">
    <svg viewBox="0 0 {W} {H}" role="img" aria-label={title}>
      <line class="grid" x1={PAD.left} x2={W - PAD.right} y1={PAD.top} y2={PAD.top} />
      <line class="axis" x1={PAD.left} x2={W - PAD.right} y1={PAD.top + plotH} y2={PAD.top + plotH} />
      <text class="tick" x={PAD.left - 4} y={PAD.top + 4} text-anchor="end">{format(top)}</text>
      <text class="tick" x={PAD.left - 4} y={PAD.top + plotH} text-anchor="end">0</text>
      {#if days.length}
        <text class="tick" x={PAD.left} y={H - 4}>{short(days[0].day)}</text>
        <text class="tick" x={W - PAD.right} y={H - 4} text-anchor="end">{short(days[days.length - 1].day)}</text>
      {/if}

      {#each days as d, i (d.day)}
        <path class={{ bar: true, dim: hover !== null && hover !== i }} d={column(i, values[i])} />
        <!-- hit target: the whole band, taller than the mark -->
        <rect
          class="hit"
          role="presentation"
          x={PAD.left + i * band}
          y={PAD.top}
          width={band}
          height={plotH}
          onpointerenter={() => (hover = i)}
          onpointerleave={() => (hover = null)}
        />
      {/each}
    </svg>
    {#if hover !== null}
      <div class="tip" style:left="{((x(hover) + barW / 2) / W) * 100}%">
        <b>{format(values[hover])}</b>
        <span>{short(days[hover].day)}</span>
      </div>
    {/if}
  </div>
</figure>

<style>
  figure {
    margin: 0;
  }

  figcaption {
    font-size: 12px;
    color: var(--muted);
    margin-bottom: 4px;
  }

  .wrap {
    position: relative;
  }

  svg {
    display: block;
    width: 100%;
    height: auto;
  }

  .grid,
  .axis {
    stroke: #2a241d;
    stroke-width: 1;
  }

  .tick {
    fill: var(--muted);
    font-size: 9px;
  }

  .bar {
    fill: #bf953a;
  }

  .bar.dim {
    opacity: 0.45;
  }

  .hit {
    fill: transparent;
  }

  .tip {
    position: absolute;
    top: -6px;
    transform: translate(-50%, -100%);
    pointer-events: none;
    white-space: nowrap;
    padding: 3px 7px;
    font-size: 12px;
    background: rgba(12, 10, 8, 0.96);
    border: 1px solid var(--border);
    border-radius: 4px;
  }

  .tip span {
    color: var(--muted);
    margin-left: 4px;
  }
</style>
