import { useEffect, useRef, useState } from 'react'
import { api, type Camera, type Look, type Mode, type State, type Thumb } from './api'
import { Bin, Group, Icon, NameField, Picture, Radios, Row, Slider, Sure, Switch } from './controls'
import { Framing } from './framing'
import { nine, type Keys } from './keys'
import { FLAT, matches, PLAIN, TONES, type Preset } from './look'
import type { Scene } from './scenes'

export type PanelProps = {
  s: State
  look: Look
  setLook(p: Partial<Look>): void
  presets: Preset[]
  setPresets(p: Preset[]): void
  scenes: Scene[]
  scene: string | null
  setScenes(all: Scene[], now: string | null): void
  useScene(x: Scene): void
  thumb: Thumb | null
  keys: Keys
  say(t: string): void
}
const times = (v: number) => v.toFixed(1) + '×',
  signed = (v: number) => (v > 0 ? '+' : '') + v

/** Magnification of the lens itself. 1 when the phone can't tell. */
export const lensFactor = (c: Camera | null) => c?.lenses.find(l => l.id === c.lens)?.factor ?? 1

/** Back or front first, then the lenses on that side with the magnification printed on them. */
function Lenses({ c, wanted }: { c: Camera; wanted: string | null }) {
  const now = wanted ?? c.lens,
    front = !!c.lenses.find(l => l.id === now)?.front,
    back = useRef<string | null>(null)
  if (now && !front) back.current = now
  const side = (f: boolean) => c.lenses.filter(l => l.front === f),
    use = (lens: string) => api.send({ do: 'camera', lens }),
    list = side(front)
  const flip = (f: boolean) => {
    const to = f ? side(true)[0] : (side(false).find(l => l.id === back.current) ?? side(false)[0])
    if (to) use(to.id)
  }
  return (
    <Group title="Lens">
      {!!side(true).length && !!side(false).length && (
        <Radios
          kind="seg"
          label="Side"
          options={[
            { value: false, label: 'Back' },
            { value: true, label: 'Front' },
          ]}
          value={front}
          onChange={flip}
        />
      )}
      {list.length > 1 && (
        <Radios
          kind="lenses"
          label={front ? 'Front lenses' : 'Back lenses'}
          value={now ?? ''}
          onChange={use}
          options={list.map(l => ({
            value: l.id,
            label: (
              <>
                <b className={l.kind !== 'auto' && !l.factor ? 'name' : undefined} title={l.label}>
                  {l.kind === 'auto' ? 'Auto' : l.factor ? l.factor + '×' : l.label}
                </b>
                <small>{l.kind === 'auto' ? 'All lenses' : l.factor ? l.label : 'Fixed lens'}</small>
              </>
            ),
          }))}
        />
      )}
    </Group>
  )
}

export function CameraPanel({ s, look, setLook, thumb }: PanelProps) {
  const c = s.camera,
    z = c?.zoomRange,
    shape = thumb ? thumb.width / thumb.height : 16 / 9,
    f = lensFactor(c),
    // Firefox on Android gives only the picture.
    bare = c?.status === 'live' && !z && !c.torchAvailable && !c.whiteBalanceLock
  return (
    <>
      <h2>Camera</h2>
      {!!c && c.lenses.length > 1 && <Lenses c={c} wanted={s.want.lens} />}
      {z && (
        <Slider
          label="Lens zoom"
          min={z.min * f}
          max={z.max * f}
          step={0.1}
          reset={Math.max(1, z.min) * f}
          value={(s.want.zoom ?? c.zoom ?? 1) * f}
          format={times}
          onChange={v => api.send({ do: 'camera', zoom: v / f })}
        />
      )}
      <Group title="Framing" value={times(look.zoom)}>
        <Framing {...{ look, thumb, shape }} onChange={setLook} />
      </Group>
      {c?.whiteBalanceLock && (
        <Group title="White balance">
          <Radios
            kind="seg"
            label="White balance"
            options={[
              { value: false, label: 'Auto' },
              { value: true, label: 'Locked' },
            ]}
            value={s.want.whiteBalanceLocked}
            onChange={whiteBalanceLocked => api.send({ do: 'camera', whiteBalanceLocked })}
          />
        </Group>
      )}
      {!bare && (
        <Switch
          label="Torch"
          on={!!c?.torchAvailable && s.want.torch}
          off={!c?.torchAvailable && 'This lens can’t use the torch'}
          onChange={torch => api.send({ do: 'camera', torch })}
        />
      )}
      <p className="note">
        {bare ? 'The phone’s browser offers no zoom or torch here.' : 'Focus and exposure stay automatic.'}
      </p>
    </>
  )
}

const MODES: { value: Mode; name: string; text: string }[] = [
  { value: 'call', name: 'Call', text: 'Lowest delay, for video calls' },
  { value: 'studio', name: 'Studio', text: 'Best picture, for recording' },
  { value: 'remote', name: 'Remote', text: 'Adapts to slow connections' },
]
const SIZES = [
  { value: 720, label: '720p' },
  { value: 1080, label: '1080p' },
  { value: 2160, label: '4K' },
]
const p = (h: number) => (h >= 2160 ? '4K' : h + 'p')
export const rate = (kbps: number) => (kbps >= 1000 ? (kbps / 1000).toFixed(1) + ' Mb/s' : kbps + ' kb/s')
export function QualityPanel({ s }: PanelProps) {
  const w = s.want,
    t = s.stats,
    c = s.camera,
    short = t ? Math.min(t.width, t.height) : 0
  const row = (name: string, asked: string, actual: string | undefined, low = false) => (
    <>
      <span>{name}</span>
      <b>{asked}</b>
      <b className={low ? 'low' : ''}>{actual ?? '–'}</b>
    </>
  )
  const size = (height: number, fps: number) => api.send({ do: 'size', width: (height * 16) / 9, height, fps })
  return (
    <>
      <h2>Quality</h2>
      <Radios
        kind="modes"
        label="Mode"
        options={MODES.map(m => ({
          value: m.value,
          label: (
            <>
              {m.name}
              <small>{m.text}</small>
            </>
          ),
        }))}
        value={w.mode}
        onChange={mode => api.send({ do: 'mode', mode })}
      />
      <Group title="Resolution">
        <Radios kind="seg" label="Resolution" options={SIZES} value={w.height} onChange={h => size(h, w.fps)} />
      </Group>
      <Group title="Frame rate">
        <Radios
          kind="seg"
          label="Frame rate"
          options={[
            { value: 30, label: '30' },
            { value: 60, label: '60' },
          ]}
          value={w.fps}
          onChange={fps => size(w.height, fps)}
        />
        {!!c?.fps && c.fps < w.fps - 1 && (
          <p className="note">
            This camera gives {Math.round(c.fps)} fps at {p(Math.min(c.width, c.height))}.
            {w.height > 720 && ' 720p may allow 60 fps.'}
          </p>
        )}
      </Group>
      <div className="kv">
        <span />
        <span>Wanted</span>
        <span>Now</span>
        {row('Resolution', p(w.height), t?.width ? p(short) : undefined, short > 0 && short < w.height)}
        {row('Frame rate', String(w.fps), t ? t.fps.toFixed(0) : undefined, !!t && t.fps < w.fps * 0.85)}
        {row('Bitrate', 'Auto', t ? rate(t.kbps) : undefined)}
        {row('Lost packets', '', t ? t.lossPercent.toFixed(1) + '%' : undefined, !!t && t.lossPercent > 3)}
        {row(
          'Network round trip',
          '',
          t?.rttMs != null ? Math.round(t.rttMs) + ' ms' : undefined,
          !!t?.rttMs && t.rttMs > 150,
        )}
        {row('Processing', '', t ? t.receiveMs.toFixed(0) + ' ms' : undefined)}
      </div>
    </>
  )
}

export const ImagePanel = ({ look, setLook }: PanelProps) => (
  <>
    <h2>
      Image
      <button className="soft mini" disabled={matches(look, FLAT)} onClick={() => setLook(FLAT)}>
        Reset
      </button>
    </h2>
    <div className="group">
      {(Object.keys(TONES) as (keyof typeof TONES)[]).map(k => (
        <Slider
          key={k}
          label={TONES[k]}
          min={-50}
          max={50}
          step={1}
          reset={PLAIN[k]}
          value={look[k]}
          format={signed}
          onChange={v => setLook({ [k]: v })}
        />
      ))}
    </div>
  </>
)

export function PresetsPanel({ look, setLook, presets, setPresets, thumb, keys, say }: PanelProps) {
  const caps = nine('preset').map(a => keys[a])
  const at = presets.findIndex(x => matches(x, look)),
    own = presets[at]?.own
  const [fresh, setFresh] = useState<number | null>(null),
    [ask, setAsk] = useState<number | null>(null)
  // Only right after saving, as with the scenes.
  useEffect(() => {
    if (fresh === at) setFresh(null)
    setAsk(null)
  }, [at])
  const save = () => {
    let n = 1
    while (presets.some(x => x.name === 'Preset ' + n)) n++
    const { brightness, contrast, saturation, temperature } = look,
      name = 'Preset ' + n
    setPresets([...presets, { name, own: true, brightness, contrast, saturation, temperature }])
    setFresh(presets.length)
    say('Saved as ' + name)
  }
  return (
    <>
      <h2>
        Presets
        <button className="soft mini" disabled={at >= 0} onClick={save}>
          Save current
        </button>
      </h2>
      <Radios
        kind="looks"
        label="Presets"
        value={at}
        onChange={i => setLook(tone(presets[i]))}
        options={presets.map((x, i) => ({
          value: i,
          label: (
            <span className="look">
              <div>
                <Picture thumb={thumb} tone={x} />
                {caps[i] && <kbd>{caps[i]}</kbd>}
              </div>
              <span>{x.name}</span>
            </span>
          ),
        }))}
      />
      {own && (
        <div className="edit" key={at}>
          <NameField
            label="Preset name"
            name={presets[at].name}
            fresh={fresh === at}
            onChange={name => setPresets(presets.map((x, i) => (i === at ? { ...x, name } : x)))}
          />
          {ask === at ? (
            <Sure
              yes="Delete preset"
              onYes={() => {
                setPresets(presets.filter((_, i) => i !== at))
                setLook(FLAT)
              }}
              onNo={() => setAsk(null)}
            />
          ) : (
            <div className="btns">
              <button className="soft mini" onClick={() => setAsk(at)}>
                Delete
              </button>
            </div>
          )}
        </div>
      )}
    </>
  )
}
export const tone = ({ brightness, contrast, saturation, temperature }: Preset) => ({
  brightness,
  contrast,
  saturation,
  temperature,
})

const STATE = {
  missing: ['', 'Not installed'],
  outdated: ['warn', 'Needs an update'],
  working: ['', 'Working…'],
  ready: ['ok', 'Ready'],
} as const
export function WebcamPanel({ s }: PanelProps) {
  const w = s.webcam,
    live = s.phase === 'live' || s.phase === 'weak',
    [ask, setAsk] = useState(false)
  const [dot, text] =
      w.status === 'ready' && w.inUse ? ['ok', live ? 'In use' : 'In use, no picture'] : STATE[w.status],
    set = w.status !== 'ready'
  return (
    <>
      <h2>Webcam</h2>
      <div className="card">
        <div className="cam">
          <span className="badge">
            <Icon name="Webcam" />
          </span>
          <b>{w.status === 'missing' ? s.app : w.name}</b>
          <span className="status">
            <i className={'dot ' + dot} />
            {text}
          </span>
          {!set && !ask && <Bin label="Remove webcam" onClick={() => setAsk(true)} />}
        </div>
        {!set && ask && (
          <div className="sure">
            <span>Other apps lose this camera.</span>
            <Sure
              yes="Remove webcam"
              onYes={() => {
                setAsk(false)
                api.send({ do: 'webcamRemove' })
              }}
              onNo={() => setAsk(false)}
            />
          </div>
        )}
      </div>
      {w.problem && (
        <p className="alert" role="alert">
          <Icon name="Warning" />
          {w.problem}
        </p>
      )}
      {set ? (
        <>
          <p className="note">
            {w.status === 'outdated'
              ? 'Close apps that use the camera, then update.'
              : 'Makes your phone a camera for Discord, Zoom, OBS and other apps.'}
          </p>
          <div className="group">
            <button
              className="soft main"
              disabled={w.status === 'working'}
              onClick={() => api.send({ do: 'webcamSetUp' })}
            >
              {w.status === 'working' ? 'Working…' : w.status === 'outdated' ? 'Update webcam' : 'Set up webcam'}
            </button>
            <p className="note mid">{s.linux ? 'Asks for your password once.' : 'Windows asks for permission once.'}</p>
          </div>
        </>
      ) : (
        <Group title="Use it in another app">
          <div className="card">
            <Row icon="Settings" title="Open its video settings" note="Discord, Zoom, OBS and others" />
            <Row icon="Check" title="Choose this camera" note={w.name} full={w.name} />
          </div>
          <p className="note">Works in one app at a time, in 1080p.</p>
        </Group>
      )}
    </>
  )
}

const when = (t: number) => {
  const d = Math.floor((Date.now() / 1000 - t) / 86400)
  return d < 1
    ? 'Used today'
    : d === 1
      ? 'Used yesterday'
      : d < 31
        ? `Used ${d} days ago`
        : `Used ${new Date(t * 1000).toLocaleDateString(undefined, { dateStyle: 'medium' })}`
}
export function PhonesPanel({ s }: PanelProps) {
  const [ask, setAsk] = useState<string | null>(null)
  useEffect(() => {
    if (!s.devices.some(d => d.id === ask)) setAsk(null)
  }, [s.devices, ask])
  return (
    <>
      <h2>
        Phones
        <button className="soft mini" onClick={() => api.send({ do: 'showCode' })}>
          Add phone
        </button>
      </h2>
      {!s.devices.length && <p className="note">No phones yet. Add one to start.</p>}
      {!!s.devices.length && (
        <ul className="card phones">
          {s.devices.map(d => (
            <li key={d.id}>
              <i className={'dot still' + (s.connected === d.id ? ' ok' : '')} />
              <NameField
                label="Phone name"
                name={d.name}
                onChange={name => api.send({ do: 'rename', id: d.id, name })}
              />
              <small>{s.connected === d.id ? 'Connected' : when(d.lastSeen)}</small>
              {ask === d.id ? (
                <Sure yes="Remove phone" onYes={() => api.send({ do: 'revoke', id: d.id })} onNo={() => setAsk(null)} />
              ) : (
                <Bin label={'Remove ' + d.name} onClick={() => setAsk(d.id)} />
              )}
            </li>
          ))}
        </ul>
      )}
      <Group title="Connect through">
        <div className="card">
          <Way
            name="Home network"
            text={s.useLocal ? (s.lan ?? 'No network') : 'Works without an account'}
            on={s.useLocal}
            via="local"
          />
          <Way
            name="Tailscale"
            text={
              s.useTailscale
                ? s.tailscale?.state === 'ready'
                  ? s.tailscale.name!
                  : 'Needs attention'
                : 'Works away from home'
            }
            on={s.useTailscale}
            via="tailscale"
          />
        </div>
      </Group>
      {s.useLocal && (
        <Group title="New phone at home?">
          <div className="card">
            <Row title="Trust this PC" note="Once per phone">
              <button className="soft mini" onClick={() => api.send({ do: 'certificateSteps', open: true })}>
                Show steps
              </button>
            </Row>
          </div>
        </Group>
      )}
    </>
  )
}
type WayProps = { name: string; text: string; on: boolean; via: 'tailscale' | 'local' }
const Way = ({ name, text, on, via }: WayProps) => (
  <Row title={name} note={text} full={text}>
    <button className="soft mini" onClick={() => api.send(on ? { do: 'showCode', via } : { do: 'use', via })}>
      {on ? 'Show code' : 'Set up'}
    </button>
  </Row>
)
