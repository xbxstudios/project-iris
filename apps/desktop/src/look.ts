import type { Look, Thumb, Tone } from './api'

export const TONES = {
  brightness: 'Brightness',
  contrast: 'Contrast',
  saturation: 'Saturation',
  temperature: 'Temperature',
} as const
export const FLAT: Tone = { brightness: 0, contrast: 0, saturation: 0, temperature: 0 }
export const PLAIN: Look = { ...FLAT, aspect: null, zoom: 1, x: 0, y: 0, turns: 0, mirror: false }
export type Preset = Tone & { name: string; own?: boolean }
export const BUILT_IN: Preset[] = [
  { name: 'None', ...FLAT },
  { name: 'Desk', brightness: 6, contrast: 8, saturation: -4, temperature: 10 },
  { name: 'Evening', brightness: 14, contrast: 4, saturation: -8, temperature: -18 },
  { name: 'Punchy', brightness: 2, contrast: 22, saturation: 18, temperature: 0 },
]
export const matches = (p: Tone, l: Tone) => (Object.keys(TONES) as (keyof Tone)[]).every(k => p[k] === l[k])

/** Part of the upright picture that stays visible, 0 to 1. Same math as `View` in crates/iris-media/src/look.rs. */
export function region(l: Look, shape: number) {
  const a = l.aspect ?? shape
  const w = Math.min(1, a / shape) / l.zoom,
    h = Math.min(1, shape / a) / l.zoom
  return { w, h, x: ((1 + l.x) * (1 - w)) / 2, y: ((1 + l.y) * (1 - h)) / 2 }
}

/** Same math as `adjust` in crates/iris-media/src/windows/shader.hlsl, for the small preset pictures. */
export function toned(t: Thumb, l: Tone): ImageData {
  const out = new Uint8ClampedArray(t.rgba),
    b = 1 + l.brightness / 100,
    c = 1 + l.contrast / 100,
    s = 1 + l.saturation / 50,
    k = l.temperature / 250
  const gain = [1 + k, 1 + k * 0.15, 1 - k].map(x => x * b * c),
    lift = 127.5 * (1 - c)
  for (let i = 0; i < out.length; i += 4) {
    const r = out[i] * gain[0] + lift,
      g = out[i + 1] * gain[1] + lift,
      v = out[i + 2] * gain[2] + lift,
      grey = r * 0.2126 + g * 0.7152 + v * 0.0722
    out[i] = grey + (r - grey) * s
    out[i + 1] = grey + (g - grey) * s
    out[i + 2] = grey + (v - grey) * s
  }
  return new ImageData(out, t.width, t.height)
}
