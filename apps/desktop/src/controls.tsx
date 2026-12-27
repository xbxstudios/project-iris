/*
Copyright © Nucleo
Version 1.3, January 3, 2024
Nucleo Icons
https://nucleoapp.com/
- Redistribution of icons is prohibited.
- Icons are restricted for use only within the product they are bundled with.

For more details:
https://nucleoapp.com/license
*/
import { useEffect, useRef, useState, type CSSProperties, type KeyboardEvent, type ReactNode } from 'react'
import {
  IconArrowDottedRotateAnticlockwiseOutline18,
  IconCameraOutline18,
  IconCheckOutline18,
  IconChevronDownOutline18,
  IconCrosshairsOutline18,
  IconFiles2Outline18,
  IconGear2Outline18,
  IconKeyboardOutline18,
  IconLayers3Outline18,
  IconHeartOutline18,
  IconImageOutline18,
  IconFolderOpenOutline18,
  IconCircleInfoOutline18,
  IconGauge3Outline18,
  IconHouse2Outline18,
  IconLaptopMobileOutline18,
  IconLockOutline18,
  IconRefresh2Outline18,
  IconShieldCheckOutline18,
  IconSlidersOutline18,
  IconTrashOutline18,
  IconTriangleWarningOutline18,
  IconVideoOutline18,
  IconWandSparkleOutline18,
  IconXmarkOutline18,
} from 'nucleo-ui-essential-outline-18'
import type { Thumb, Tone } from './api'
import { FLAT, toned } from './look'

/** Nucleo UI Essential has no mirror icon, so this one is drawn on its 18 px grid with its line width. */
const Mirror = ({ className }: { className?: string; strokeWidth?: number | string }) => (
  <svg
    className={className}
    viewBox="0 0 18 18"
    fill="none"
    stroke="currentColor"
    strokeWidth="1.5"
    strokeLinecap="round"
    strokeLinejoin="round"
    aria-hidden="true"
  >
    <path d="M9 2.75v12.5M6.25 5.5v7H2.25zM11.75 5.5v7h4z" />
  </svg>
)
const ICONS = {
  Camera: IconCameraOutline18,
  Quality: IconGauge3Outline18,
  Image: IconSlidersOutline18,
  Presets: IconWandSparkleOutline18,
  Scenes: IconLayers3Outline18,
  Webcam: IconVideoOutline18,
  Phones: IconLaptopMobileOutline18,
  Mirror,
  Rotate: IconRefresh2Outline18,
  Center: IconCrosshairsOutline18,
  Copy: IconFiles2Outline18,
  Check: IconCheckOutline18,
  Tailscale: IconShieldCheckOutline18,
  Home: IconHouse2Outline18,
  Locked: IconLockOutline18,
  Video: IconVideoOutline18,
  Warning: IconTriangleWarningOutline18,
  Remove: IconTrashOutline18,
  Settings: IconGear2Outline18,
  Keys: IconKeyboardOutline18,
  Info: IconCircleInfoOutline18,
  Heart: IconHeartOutline18,
  Snapshot: IconImageOutline18,
  Folder: IconFolderOpenOutline18,
  More: IconChevronDownOutline18,
  Off: IconXmarkOutline18,
  Undo: IconArrowDottedRotateAnticlockwiseOutline18,
}
export type IconName = keyof typeof ICONS
export const Icon = ({ name, big }: { name: IconName; big?: boolean }) => {
  const I = ICONS[name]
  return <I className={big ? 'i big' : 'i'} strokeWidth={big ? 1.25 : 1.5} aria-hidden="true" />
}
export const Btn = ({ main, onClick, children }: { main?: boolean; onClick(): void; children: ReactNode }) => (
  <button className={'soft' + (main ? ' main' : '')} onClick={onClick}>
    {children}
  </button>
)
export const Qr = ({ svg, label }: { svg: string; label: string }) => (
  <div className="qr" role="img" aria-label={label} dangerouslySetInnerHTML={{ __html: svg }} />
)
/** No movement: the keyboard was used last, or the person asked for less of it. */
export const calm = () =>
  'instant' in document.documentElement.dataset || matchMedia('(prefers-reduced-motion:reduce)').matches
export const vars = (v: Record<string, string | number>) => v as CSSProperties

export const Group = ({ title, value, children }: { title?: string; value?: string; children: ReactNode }) => (
  <div className="group">
    {title && (
      <h3>
        {title}
        {value && <output>{value}</output>}
      </h3>
    )}
    {children}
  </div>
)

type Choice<T> = { value: T; label: ReactNode; off?: string }
/** One choice out of several, with arrow-key movement. */
export function Radios<T>({
  kind,
  label,
  options,
  value,
  onChange,
}: {
  kind: string
  label: string
  options: Choice<T>[]
  value: T
  onChange(v: T): void
}) {
  const at = options.findIndex(o => o.value === value)
  const keys = (e: KeyboardEvent<HTMLDivElement>) => {
    const d = { ArrowRight: 1, ArrowDown: 1, ArrowLeft: -1, ArrowUp: -1 }[e.key]
    if (!d) return
    e.preventDefault()
    const bs = [...e.currentTarget.querySelectorAll<HTMLButtonElement>('button:not(:disabled)')],
      n = bs[(bs.indexOf(document.activeElement as HTMLButtonElement) + d + bs.length) % bs.length]
    n?.click()
    n?.focus()
  }
  return (
    <div
      className={kind}
      role="radiogroup"
      aria-label={label}
      onKeyDown={keys}
      style={vars({ '--n': options.length, '--i': Math.max(0, at), '--o': at < 0 ? 0 : 1 })}
    >
      {options.map((o, i) => (
        <button
          key={i}
          role="radio"
          aria-checked={i === at}
          tabIndex={i === Math.max(0, at) ? 0 : -1}
          disabled={!!o.off}
          title={o.off}
          className={kind === 'wrap' ? 'soft' : undefined}
          onClick={() => onChange(o.value)}
        >
          {o.label}
        </button>
      ))}
    </div>
  )
}

let android = false
/** Whether the phone runs Android, and the switch for it. A few steps differ there. The last choice counts everywhere. */
export function usePhoneKind(): [boolean, ReactNode] {
  const [on, set] = useState(android)
  const choose = (v: boolean) => {
    android = v
    set(v)
  }
  return [
    on,
    <Radios
      kind="seg"
      label="Kind of phone"
      options={[
        { value: false, label: 'iPhone' },
        { value: true, label: 'Android' },
      ]}
      value={on}
      onChange={choose}
    />,
  ]
}

type SliderProps = {
  label: string
  value: number
  min: number
  max: number
  step: number
  reset: number
  format(v: number): string
  onChange(v: number): void
}
const clamp = (v: number, a: number, b: number) => Math.min(b, Math.max(a, +v.toFixed(2)))
export function Slider({ label, value, min, max, step, reset, format, onChange }: SliderProps) {
  const p = (value - min) / (max - min || 1),
    mid = min < 0
  const keys = (e: KeyboardEvent) => {
    const d = { ArrowUp: 1, ArrowRight: 1, ArrowDown: -1, ArrowLeft: -1 }[e.key]
    if (d && e.shiftKey) {
      e.preventDefault()
      onChange(clamp(value + d * step * 10, min, max))
    } else if (e.key === 'Backspace' || e.key === 'Delete') onChange(reset)
  }
  return (
    <div className={'sl' + (mid ? ' mid' : '')} title="Double-click to reset" style={vars({ '--p': p })}>
      <div className="fill" />
      <input
        type="range"
        aria-label={label}
        aria-valuetext={format(value)}
        {...{ min, max, step, value }}
        onChange={e => onChange(clamp(+e.target.value, min, max))}
        onDoubleClick={() => onChange(reset)}
        onKeyDown={keys}
      />
      <span>{label}</span>
      <output>{format(value)}</output>
    </div>
  )
}

/** A name that can be changed in place. Enter keeps the new one, Escape the old one. `fresh` starts with it selected. */
export function NameField({
  label,
  name,
  fresh,
  onChange,
}: {
  label: string
  name: string
  fresh?: boolean
  onChange(name: string): void
}) {
  const ref = useRef<HTMLInputElement>(null)
  useEffect(() => {
    if (fresh) ref.current?.select()
  }, [fresh])
  return (
    <input
      ref={ref}
      className="rename"
      title={name}
      defaultValue={name}
      key={name}
      maxLength={40}
      aria-label={label}
      onBlur={e => {
        const n = e.target.value.trim()
        if (n && n !== name) onChange(n)
        else e.target.value = name
      }}
      onKeyDown={e => {
        if (e.key === 'Enter') e.currentTarget.blur()
        if (e.key === 'Escape') {
          e.stopPropagation()
          e.currentTarget.value = name
          e.currentTarget.blur()
        }
      }}
    />
  )
}

/** One line of a card: what it is on the left, what can be done on the right. */
export const Row = ({
  title,
  note,
  full,
  icon,
  children,
}: {
  title: string
  note?: ReactNode
  /** The whole note, where it can be too long for its line. */
  full?: string
  icon?: IconName
  children?: ReactNode
}) => (
  <div className={icon || full ? 'set-row way' : 'set-row'}>
    {icon && <Icon name={icon} />}
    <div>
      {title}
      {note && <small title={full}>{note}</small>}
    </div>
    {children}
  </div>
)
/** Asks before something is removed. Closing it again is the easy way out. */
export const Sure = ({
  yes,
  no,
  onYes,
  onNo,
}: {
  yes: string
  /** For what can't be undone. It has the focus then, so pressing Enter twice does nothing. */
  no?: string
  onYes(): void
  onNo(): void
}) => (
  <div className="btns">
    <button className="soft mini danger" autoFocus={!no} onClick={onYes}>
      {yes}
    </button>
    <button className="soft mini" autoFocus={!!no} onClick={onNo}>
      {no ?? 'Keep'}
    </button>
  </div>
)
export const Bin = ({ label, onClick }: { label: string; onClick(): void }) => (
  <button className="bin" aria-label={label} title={label} onClick={onClick}>
    <Icon name="Remove" />
  </button>
)

export const Switch = ({
  label,
  on,
  off,
  onChange,
}: {
  label: string
  on: boolean
  off?: string | false
  onChange(v: boolean): void
}) => (
  <button
    className="sw"
    role="switch"
    aria-checked={on}
    disabled={!!off}
    title={off || undefined}
    onClick={() => onChange(!on)}
  >
    <span>{label}</span>
    <i />
  </button>
)

export function Picture({ thumb, tone = FLAT }: { thumb: Thumb | null; tone?: Tone }) {
  const ref = useRef<HTMLCanvasElement>(null)
  useEffect(() => {
    if (thumb) ref.current?.getContext('2d')?.putImageData(toned(thumb, tone), 0, 0)
  }, [thumb, tone])
  return <canvas ref={ref} width={thumb?.width ?? 16} height={thumb?.height ?? 9} aria-hidden="true" />
}
