import { useRef, useState, type KeyboardEvent, type PointerEvent } from 'react'
import type { Look, Thumb } from './api'
import { Icon, Picture, Radios, vars, type IconName } from './controls'
import { region } from './look'

const SHAPES = [
  { value: null, label: 'Full' },
  { value: 4 / 3, label: '4:3' },
  { value: 1, label: '1:1' },
  { value: 9 / 16, label: '9:16' },
]
const lim = (v: number) => Math.max(-1, Math.min(1, v))

/** Choose which part of the picture is used: drag the outline, zoom beside it. Happens on the PC, not on the phone. */
export function Framing({
  look,
  thumb,
  shape,
  onChange,
}: {
  look: Look
  thumb: Thumb | null
  shape: number
  onChange(p: Partial<Look>): void
}) {
  const drag = useRef<{ x: number; y: number; lx: number; ly: number } | null>(null)
  const [spins, setSpins] = useState(0)
  const r = region(look, shape),
    still = r.w > 0.999 && r.h > 0.999
  const move = (e: PointerEvent<HTMLDivElement>) => {
    const d = drag.current
    if (!d) return
    const b = e.currentTarget.getBoundingClientRect(),
      go = (from: number, by: number, room: number) => (room > 1 ? lim(from + (by * 2) / room) : from)
    onChange({ x: go(d.lx, e.clientX - d.x, b.width * (1 - r.w)), y: go(d.ly, e.clientY - d.y, b.height * (1 - r.h)) })
  }
  const keys = (e: KeyboardEvent) => {
    const m = { ArrowLeft: [-1, 0], ArrowRight: [1, 0], ArrowUp: [0, -1], ArrowDown: [0, 1] }[e.key],
      k = e.shiftKey ? 0.5 : 0.1
    if (m) {
      e.preventDefault()
      onChange({ x: lim(look.x + m[0] * k), y: lim(look.y + m[1] * k) })
    }
  }
  const act = (icon: IconName, run: () => void, on?: boolean) => (
    <button className="soft" aria-label={icon} title={icon} aria-pressed={on} onClick={run}>
      <Icon name={icon} />
    </button>
  )
  return (
    <>
      <div className="framing">
        <div
          className={'pad' + (still ? ' still' : '')}
          style={{ aspectRatio: shape }}
          role="group"
          tabIndex={0}
          aria-label="Position. Use the arrow keys to move the picture."
          title={still ? 'Zoom in or crop first, then drag to position' : 'Drag to position. Double-click to center.'}
          onKeyDown={keys}
          onPointerDown={e => {
            drag.current = { x: e.clientX, y: e.clientY, lx: look.x, ly: look.y }
            e.currentTarget.setPointerCapture(e.pointerId)
          }}
          onPointerMove={move}
          onPointerUp={() => (drag.current = null)}
          onPointerCancel={() => (drag.current = null)}
          onDoubleClick={() => onChange({ x: 0, y: 0 })}
        >
          <Picture thumb={thumb} />
          <i style={{ left: r.x * 100 + '%', top: r.y * 100 + '%', width: r.w * 100 + '%', height: r.h * 100 + '%' }} />
        </div>
        <div className="vz">
          <input
            type="range"
            min={1}
            max={4}
            step={0.05}
            value={look.zoom}
            aria-label="Crop zoom"
            aria-orientation="vertical"
            style={vars({ '--p': (look.zoom - 1) / 3 })}
            aria-valuetext={look.zoom.toFixed(1) + ' times'}
            onChange={e => onChange({ zoom: +e.target.value })}
            onDoubleClick={() => onChange({ zoom: 1 })}
          />
        </div>
      </div>
      <div className="ico" style={vars({ '--turn': spins * 180 + 'deg' })}>
        {act('Mirror', () => onChange({ mirror: !look.mirror }), look.mirror)}
        {act('Rotate', () => {
          setSpins(n => n + 1)
          onChange({ turns: (look.turns + 1) % 4 })
        })}
        {act('Center', () => onChange({ x: 0, y: 0, zoom: 1 }))}
      </div>
      <Radios kind="seg" label="Shape" options={SHAPES} value={look.aspect} onChange={aspect => onChange({ aspect })} />
    </>
  )
}
