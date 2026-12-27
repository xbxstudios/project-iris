/* Which lenses the phone has. */
import type { Lens, LensKind } from './protocol'

const LABELS: Partial<Record<LensKind, string>> = {
  front: 'Front',
  auto: 'Auto',
  ultraWide: 'Ultra wide',
  wide: 'Main',
  telephoto: 'Telephoto',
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
  const all = devices.filter(d => d.kind === 'videoinput' && !/desk view/i.test(d.label)).map(classify)
  // Phones offer several combined cameras. The one with the most lenses covers the others.
  const best = Math.max(0, ...all.filter(l => l.kind === 'auto').map(l => l.rank))
  return all
    .filter(l => l.kind !== 'auto' || l.rank === best)
    .sort((a, b) => ORDER.indexOf(a.kind) - ORDER.indexOf(b.kind))
    .map(({ rank: _, ...l }) => l)
}
