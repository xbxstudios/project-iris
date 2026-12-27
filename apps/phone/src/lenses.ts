/* Which lenses the phone has. */
import type { Lens, LensKind } from './protocol'

const LABELS: Partial<Record<LensKind, string>> = {
  front: 'Front',
  auto: 'Auto',
  ultraWide: 'Ultra wide',
  wide: 'Main',
  telephoto: 'Telephoto',
}
/** Android only counts its cameras: "camera2 0, facing back" in Chrome, "Facing back:0" or "Camera 0, Facing back, …" in Firefox. */
const numberOf = (d: MediaDeviceInfo) => {
  const n = /(?:camera2? |facing (?:back|front):)(\d+)/i.exec(d.label)?.[1]
  return n == null ? null : Number(n)
}
/** The first camera on each side is the main one. What the others are, no browser says, so they only get a number. */
function numbered(devices: MediaDeviceInfo[]): Lens[] {
  const all = devices
    .map(d => ({ id: d.deviceId, front: /facing front/i.test(d.label), number: numberOf(d)! }))
    .sort((a, b) => a.number - b.number)
  return [false, true].flatMap(front =>
    all
      .filter(l => l.front === front)
      .map(({ id }, i): Lens => {
        const kind = i ? 'other' : front ? 'front' : 'wide'
        return i
          ? { id, front, kind, label: `${front ? 'Front' : 'Back'} ${i + 1}`, factor: null }
          : { id, front, kind, label: LABELS[kind]!, factor: 1 }
      }),
  )
}
/** Safari only gives names, so kind and magnification come from those. Works for the names iOS uses in English; others stay plain. */
function classify(d: MediaDeviceInfo): Lens & { rank: number } {
  const n = d.label.toLowerCase(),
    // Only cameras have it, and not in every browser.
    c = (d as Partial<InputDeviceInfo>).getCapabilities?.() || {},
    front = c.facingMode?.includes('user') || /front/.test(n)
  const kind: LensKind = front
    ? 'front'
    : /triple|dual/.test(n)
      ? 'auto'
      : /ultra wide/.test(n)
        ? 'ultraWide'
        : /telephoto/.test(n)
          ? 'telephoto'
          : n === 'back camera'
            ? 'wide'
            : 'other'
  const factors: Record<LensKind, number | null> = {
    front: 1,
    auto: 1,
    ultraWide: 0.5,
    wide: 1,
    telephoto: tele(),
    other: null,
  }
  return {
    id: d.deviceId,
    label: LABELS[kind] || d.label || 'Camera',
    front,
    kind,
    factor: factors[kind],
    rank: /triple/.test(n) ? 3 : /dual wide/.test(n) ? 2 : 1,
  }
}
/** Safari hides the model. Screen size settles the telephoto lens on some; elsewhere no number is better than a wrong one. */
function tele() {
  const s = [screen.width, screen.height].sort((a, b) => a - b).join('x')
  if (s === '393x852') return 3 // 14 Pro, 15 Pro
  if (s === '430x932') return document.createElement('video').canPlayType('video/mp4; codecs="av01.0.05M.08"') ? 5 : 3 // 15 Pro Max decodes AV1, 14 Pro Max doesn't
  return null
}
const ORDER: LensKind[] = ['auto', 'ultraWide', 'wide', 'telephoto', 'other', 'front']
export function listLenses(devices: MediaDeviceInfo[]): Lens[] {
  const cameras = devices.filter(d => d.kind === 'videoinput')
  if (cameras.length && cameras.every(d => numberOf(d) != null && /facing (back|front)/i.test(d.label)))
    return numbered(cameras)
  const all = cameras.filter(d => !/desk view/i.test(d.label)).map(classify)
  // Phones offer several combined cameras. The one with the most lenses covers the others.
  const best = Math.max(0, ...all.filter(l => l.kind === 'auto').map(l => l.rank))
  return all
    .filter(l => l.kind !== 'auto' || l.rank === best)
    .sort((a, b) => ORDER.indexOf(a.kind) - ORDER.indexOf(b.kind))
    .map(({ rank: _, ...l }) => l)
}
