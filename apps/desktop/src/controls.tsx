import { useEffect, useRef, type CSSProperties, type KeyboardEvent, type ReactNode } from 'react'
import type { Thumb, Tone } from './api'
import { FLAT, toned } from './look'

const PATHS = {
  Camera: <><rect x="3" y="7" width="18" height="13" rx="4" /><circle cx="12" cy="13.5" r="3.5" /><path d="M9 7l1.2-2.2h3.6L15 7" /></>,
  Quality: <><path d="M4 18a8.5 8.5 0 1 1 16 0" /><path d="M12 15l4-5" /></>,
  Image: <><path d="M4 7h9M19 7h1M4 17h1M11 17h9" /><circle cx="16" cy="7" r="2.6" /><circle cx="8" cy="17" r="2.6" /></>,
  Presets: <><rect x="4" y="4" width="7" height="7" rx="2" /><rect x="13" y="4" width="7" height="7" rx="2" /><rect x="4" y="13" width="7" height="7" rx="2" /><rect x="13" y="13" width="7" height="7" rx="2" /></>,
  Phones: <><rect x="7" y="3" width="10" height="18" rx="3" /><path d="M11 6h2" /></>,
  Mirror: <path d="M12 4v16M9 8l-5 8h5zM15 8l5 8h-5z" />,
  Rotate: <path d="M19 12a7 7 0 1 1-2.2-5.1L19 9M19 4v5h-5" />,
  Center: <><circle cx="12" cy="12" r="3" /><path d="M12 3v3M12 18v3M3 12h3M18 12h3" /></>,
}
export type IconName = keyof typeof PATHS
export const Icon = ({ name }: { name: IconName }) => <svg className="i" viewBox="0 0 24 24" aria-hidden="true">{PATHS[name]}</svg>
export const vars = (v: Record<string, string | number>) => v as CSSProperties

export const Group = ({ title, children }: { title?: string; children: ReactNode }) => <div className="group">{title && <h3>{title}</h3>}{children}</div>

type Choice<T> = { value: T; label: ReactNode; off?: string }
/** One choice out of several, with arrow-key movement. */
export function Radios<T>({ kind, label, options, value, onChange }: { kind: string; label: string; options: Choice<T>[]; value: T; onChange(v: T): void }) {
  const at = options.findIndex(o => o.value === value)
  const keys = (e: KeyboardEvent<HTMLDivElement>) => {
    const d = { ArrowRight: 1, ArrowDown: 1, ArrowLeft: -1, ArrowUp: -1 }[e.key]
    if (!d) return
    e.preventDefault()
    const bs = [...e.currentTarget.querySelectorAll<HTMLButtonElement>('button:not(:disabled)')], n = bs[(bs.indexOf(document.activeElement as HTMLButtonElement) + d + bs.length) % bs.length]
    n?.click(); n?.focus()
  }
  return <div className={kind} role="radiogroup" aria-label={label} onKeyDown={keys} style={vars({ '--n': options.length, '--i': Math.max(0, at), '--o': at < 0 ? 0 : 1 })}>
    {options.map((o, i) => <button key={i} role="radio" aria-checked={i === at} tabIndex={i === Math.max(0, at) ? 0 : -1} disabled={!!o.off} title={o.off} className={kind === 'wrap' ? 'soft' : undefined} onClick={() => onChange(o.value)}>{o.label}</button>)}
  </div>
}

type SliderProps = { label: string; value: number; min: number; max: number; step: number; reset: number; format(v: number): string; onChange(v: number): void }
const clamp = (v: number, a: number, b: number) => Math.min(b, Math.max(a, +v.toFixed(2)))
export function Slider({ label, value, min, max, step, reset, format, onChange }: SliderProps) {
  const p = (value - min) / (max - min || 1), mid = min < 0
  const keys = (e: KeyboardEvent) => {
    const d = { ArrowUp: 1, ArrowRight: 1, ArrowDown: -1, ArrowLeft: -1 }[e.key]
    if (d && e.shiftKey) { e.preventDefault(); onChange(clamp(value + d * step * 10, min, max)) } else if (e.key === 'Backspace' || e.key === 'Delete') onChange(reset)
  }
  return <div className={'sl' + (mid ? ' mid' : '')} title="Double-click to reset">
    <div className="fill" style={{ transform: `scaleX(${mid ? 2 * p - 1 : p})` }} />
    <input type="range" aria-label={label} aria-valuetext={format(value)} {...{ min, max, step, value }} onChange={e => onChange(clamp(+e.target.value, min, max))} onDoubleClick={() => onChange(reset)} onKeyDown={keys} />
    <span>{label}</span><output>{format(value)}</output>
  </div>
}

export const Switch = ({ label, on, off, onChange }: { label: string; on: boolean; off?: string | false; onChange(v: boolean): void }) =>
  <button className="sw" role="switch" aria-checked={on} disabled={!!off} title={off || undefined} onClick={() => onChange(!on)}><span>{label}</span><i /></button>

export function Picture({ thumb, tone = FLAT }: { thumb: Thumb | null; tone?: Tone }) {
  const ref = useRef<HTMLCanvasElement>(null)
  useEffect(() => { if (thumb) ref.current?.getContext('2d')?.putImageData(toned(thumb, tone), 0, 0) }, [thumb, tone])
  return <canvas ref={ref} width={thumb?.width ?? 16} height={thumb?.height ?? 9} aria-hidden="true" />
}
