/* The controls over the live picture. */
import { caps, fit, lenses, lensNow, toggleTorch, track, want, zoomHere, zoomNext } from './camera'
import { $, keep, radio } from './page'
import type { Lens } from './protocol'
import { change } from './session'
import { sheet } from './sheet'

const EFFECT = [0.5, 1, 2, 3, 5],
  label = (v: number) => (v < 1 ? String(v).replace('0.', '.') : +v.toFixed(1) + '×')
/** Draws the live controls from what the camera really offers. */
export function draw() {
  const c = caps(),
    s: MediaTrackSettings = track?.getSettings?.() || {},
    l = lensNow(),
    f = l?.factor || 1
  const z = c.zoom,
    now = +((zoomNext ?? s.zoom ?? 1) * f).toFixed(2),
    steps = z ? EFFECT.filter(v => v >= z.min * f - 0.01 && v <= z.max * f) : [],
    widest = z ? z.min * f : 1
  // Many Android phones start between 0.6 and 0.7.
  if (widest > 0.51 && widest < 0.95) steps.unshift(+widest.toFixed(1))
  const at = steps.filter(v => v <= now + 0.01).at(-1) ?? steps[0]
  $('zooms').hidden = steps.length < 2
  // Buttons stay in place while their text changes. A new one under the finger would lose the tap.
  keep($('zooms'), steps.join(), () =>
    steps.map(v => radio(() => zoomHere(v / (lensNow()?.factor || 1)), [document.createElement('span')], v + ' times')),
  )
  steps.forEach((v, i) => {
    const b = $('zooms').children[i]
    b.setAttribute('aria-checked', String(v === at))
    b.firstChild!.textContent = v === at ? label(now) : label(v).replace('×', '')
  })
  $('torch').hidden = !c.torch
  $('torch').setAttribute('aria-pressed', String(!!want?.torch))
  $('lens').hidden = lenses.length < 2
  $('flip').hidden = !(lenses.some(l => l.front) && lenses.some(l => !l.front))
  keep($('lenses'), JSON.stringify(lenses), () => [
    ...group(
      'Back camera',
      lenses.filter(l => !l.front),
    ),
    ...group(
      'Front camera',
      lenses.filter(l => l.front),
    ),
  ])
  for (const b of $('lenses').querySelectorAll('button'))
    b.setAttribute('aria-checked', String(b.dataset.id === (picking ?? l?.id)))
}
/** One heading in the lens sheet with its lenses. */
function group(name: string, list: Lens[]) {
  if (!list.length) return []
  const h = document.createElement('h2'),
    g = document.createElement('div')
  h.textContent = name
  g.className = 'tiles'
  g.setAttribute('role', 'radiogroup')
  g.setAttribute('aria-label', name)
  g.append(
    ...list.map(x => {
      const b = document.createElement('b'),
        n = document.createElement('small')
      b.textContent = x.kind === 'auto' ? 'Auto' : x.factor ? x.factor + '×' : x.label
      if (x.kind !== 'auto' && !x.factor) b.className = 'name'
      n.textContent = x.kind === 'auto' ? 'All lenses' : x.factor ? x.label : 'Fixed lens'
      const r = radio(() => pickLens(x.id), [b, n])
      r.dataset.id = x.id
      return r
    }),
  )
  return [h, g]
}

let picking: string | null = null,
  lastBack: string | undefined
async function pickLens(id: string) {
  sheet(false)
  if (id === lensNow()?.id) return
  if (!lensNow()?.front) lastBack = lensNow()?.id
  picking = id
  document.body.dataset.busy = ''
  draw()
  try {
    await change({ ...want!, lens: id, zoom: null, torch: false }, true)
  } finally {
    picking = null
    delete document.body.dataset.busy
    draw()
  }
}
$('lens').onclick = () => {
  draw()
  sheet(true)
}
$('flip').onclick = () => {
  const back = lenses.filter(l => !l.front),
    to = lensNow()?.front ? back.find(l => l.id === lastBack) || back[0] : lenses.find(l => l.front)
  if (to) pickLens(to.id)
}
$('torch').onclick = () => toggleTorch()

/* Pinch to zoom, like the Camera app */
const fingers = new Map<number, { x: number; y: number }>()
let pinch: { from: number; zoom: number; z: { min: number; max: number } } | null = null
const spread = () => {
  const [a, b] = [...fingers.values()]
  return Math.hypot(a.x - b.x, a.y - b.y)
}
$('video').onpointerdown = e => {
  $('video').setPointerCapture(e.pointerId)
  fingers.set(e.pointerId, { x: e.clientX, y: e.clientY })
  const z = caps().zoom
  pinch = fingers.size === 2 && z ? { from: spread(), zoom: want?.zoom ?? track?.getSettings().zoom ?? 1, z } : null
}
$('video').onpointermove = e => {
  if (!fingers.has(e.pointerId)) return
  fingers.set(e.pointerId, { x: e.clientX, y: e.clientY })
  if (pinch) zoomHere(+fit((pinch.zoom * spread()) / pinch.from, pinch.z).toFixed(2))
}
$('video').onpointerup = $('video').onpointercancel = e => {
  fingers.delete(e.pointerId)
  pinch = null
}

let hintT: ReturnType<typeof setTimeout> | undefined
export function goLive() {
  document.body.dataset.view = 'live'
  $('way').hidden = true
  draw()
  $('hint').classList.remove('gone')
  clearTimeout(hintT)
  hintT = setTimeout(() => $('hint').classList.add('gone'), 6000)
}
