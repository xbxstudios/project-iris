import { useEffect, useState } from 'react'
import { api, type Look, type Mode, type State, type Thumb } from './api'
import { Group, Picture, Radios, Slider, Switch } from './controls'
import { Framing } from './framing'
import { FLAT, matches, PLAIN, TONES, type Preset } from './look'

export type PanelProps = { s: State; look: Look; setLook(p: Partial<Look>): void; presets: Preset[]; setPresets(p: Preset[]): void; thumb: Thumb | null; say(t: string): void }
const times = (v: number) => v.toFixed(1) + '×', signed = (v: number) => (v > 0 ? '+' : '') + v

export function CameraPanel({ s, look, setLook, thumb }: PanelProps) {
  const c = s.camera, z = c?.zoomRange, shape = thumb ? thumb.width / thumb.height : 16 / 9
  return <>
    <h2>Camera</h2>
    {!!c?.lenses.length && <Group title="Lens"><Radios kind="wrap" label="Lens" options={c.lenses.map(l => ({ value: l.id, label: l.label }))} value={s.want.lens ?? c.lens ?? ''} onChange={lens => api.send({ do: 'camera', lens })} /></Group>}
    {z && <Slider label="Lens zoom" min={z.min} max={z.max} step={.1} reset={Math.max(1, z.min)} value={s.want.zoom ?? c.zoom ?? 1} format={times} onChange={zoom => api.send({ do: 'camera', zoom })} />}
    <Group title="Framing" value={times(look.zoom)}><Framing {...{ look, thumb, shape }} onChange={setLook} /></Group>
    {c?.whiteBalanceLock && <Group title="White balance"><Radios kind="seg" label="White balance" options={[{ value: false, label: 'Auto' }, { value: true, label: 'Locked' }]} value={s.want.whiteBalanceLocked} onChange={whiteBalanceLocked => api.send({ do: 'camera', whiteBalanceLocked })} /></Group>}
    <Switch label="Torch" on={!!c?.torchAvailable && s.want.torch} off={!c?.torchAvailable && "This lens can't use the torch"} onChange={torch => api.send({ do: 'camera', torch })} />
    <p className="note">Focus and exposure stay automatic in Safari.</p>
  </>
}

const MODES: { value: Mode; name: string; text: string }[] = [
  { value: 'call', name: 'Call', text: 'Lowest delay, for video calls' }, { value: 'studio', name: 'Studio', text: 'Best picture, for recording' }, { value: 'remote', name: 'Remote', text: 'Adapts to slow connections' },
]
const SIZES = [{ value: 720, label: '720p' }, { value: 1080, label: '1080p' }, { value: 2160, label: '4K' }]
const p = (h: number) => h >= 2160 ? '4K' : h + 'p'
export const rate = (kbps: number) => kbps >= 1000 ? (kbps / 1000).toFixed(1) + ' Mb/s' : kbps + ' kb/s'
export function QualityPanel({ s }: PanelProps) {
  const w = s.want, t = s.stats, c = s.camera, short = t ? Math.min(t.width, t.height) : 0
  const row = (name: string, asked: string, actual: string | undefined, low = false) => <><span>{name}</span><b>{asked}</b><b className={low ? 'low' : ''}>{actual ?? '–'}</b></>
  const size = (height: number, fps: number) => api.send({ do: 'size', width: height * 16 / 9, height, fps })
  return <>
    <h2>Quality</h2>
    <Radios kind="modes" label="Mode" options={MODES.map(m => ({ value: m.value, label: <>{m.name}<small>{m.text}</small></> }))} value={w.mode} onChange={mode => api.send({ do: 'mode', mode })} />
    <Group title="Resolution"><Radios kind="seg" label="Resolution" options={SIZES} value={w.height} onChange={h => size(h, w.fps)} /></Group>
    <Group title="Frame rate"><Radios kind="seg" label="Frame rate" options={[{ value: 30, label: '30' }, { value: 60, label: '60' }]} value={w.fps} onChange={fps => size(w.height, fps)} />
      {!!c?.fps && c.fps < w.fps - 1 && <p className="note">This camera gives {Math.round(c.fps)} fps at {p(Math.min(c.width, c.height))}.{w.height > 720 && ' Try 720p for 60 fps.'}</p>}</Group>
    <div className="kv"><span /><span>Asked</span><span>Actual</span>
      {row('Resolution', p(w.height), t?.width ? p(short) : undefined, short > 0 && short < w.height)}
      {row('Frame rate', String(w.fps), t ? t.fps.toFixed(0) : undefined, !!t && t.fps < w.fps * .85)}
      {row('Bitrate', 'Auto', t ? rate(t.kbps) : undefined)}
      {row('Packet loss', '', t ? t.lossPercent.toFixed(1) + '%' : undefined, !!t && t.lossPercent > 3)}
      {row('Network round trip', '', t?.rttMs != null ? Math.round(t.rttMs) + ' ms' : undefined, !!t?.rttMs && t.rttMs > 150)}
      {row('Decode and draw', '', t ? t.receiveMs.toFixed(0) + ' ms' : undefined)}
    </div>
  </>
}

export const ImagePanel = ({ look, setLook }: PanelProps) => <>
  <h2>Image<button className="soft mini" disabled={matches(look, FLAT)} onClick={() => setLook(FLAT)}>Reset</button></h2>
  <div className="group">{(Object.keys(TONES) as (keyof typeof TONES)[]).map(k => <Slider key={k} label={TONES[k]} min={-50} max={50} step={1} reset={PLAIN[k]} value={look[k]} format={signed} onChange={v => setLook({ [k]: v })} />)}</div>
</>

export function PresetsPanel({ look, setLook, presets, setPresets, thumb, say }: PanelProps) {
  const at = presets.findIndex(x => matches(x, look)), own = presets[at]?.own
  const save = () => {
    let n = 1
    while (presets.some(x => x.name === 'Preset ' + n)) n++
    const { brightness, contrast, saturation, temperature } = look, name = 'Preset ' + n
    setPresets([...presets, { name, own: true, brightness, contrast, saturation, temperature }]); say('Saved as ' + name)
  }
  return <>
    <h2>Presets{own ? <button className="soft mini" onClick={() => { setPresets(presets.filter((_, i) => i !== at)); setLook(FLAT) }}>Delete</button> : <button className="soft mini" disabled={at >= 0} onClick={save}>Save current</button>}</h2>
    <Radios kind="looks" label="Presets" value={at} onChange={i => setLook(tone(presets[i]))} options={presets.map((x, i) => ({ value: i, label: <span className="look"><div><Picture thumb={thumb} tone={x} />{i < 9 && <kbd>Alt {i + 1}</kbd>}</div>{x.name}</span> }))} />
  </>
}
export const tone = ({ brightness, contrast, saturation, temperature }: Preset) => ({ brightness, contrast, saturation, temperature })

const when = (t: number) => { const d = Math.floor((Date.now() / 1000 - t) / 86400); return d < 1 ? 'Used today' : d === 1 ? 'Used yesterday' : `Used ${d} days ago` }
export function PhonesPanel({ s }: PanelProps) {
  const [ask, setAsk] = useState<string | null>(null)
  useEffect(() => { if (!s.devices.some(d => d.id === ask)) setAsk(null) }, [s.devices, ask])
  return <>
    <h2>Phones<button className="soft mini" onClick={() => api.send({ do: 'showCode' })}>Add phone</button></h2>
    {!s.devices.length && <p className="note">No phone is allowed to connect yet.</p>}
    <ul className="phones">{s.devices.map(d => <li key={d.id}>
      <input defaultValue={d.name} key={d.name} maxLength={40} aria-label="Phone name" onBlur={e => { const n = e.target.value.trim(); if (n && n !== d.name) api.send({ do: 'rename', id: d.id, name: n }); else e.target.value = d.name }} onKeyDown={e => { if (e.key === 'Enter') e.currentTarget.blur(); if (e.key === 'Escape') { e.stopPropagation(); e.currentTarget.value = d.name; e.currentTarget.blur() } }} />
      <small>{s.connected === d.id ? 'Connected' : when(d.lastSeen)}</small>
      {ask === d.id
        ? <div className="btns"><button className="soft mini danger" autoFocus onClick={() => api.send({ do: 'revoke', id: d.id })}>Remove phone</button><button className="soft mini" onClick={() => setAsk(null)}>Keep</button></div>
        : <button className="soft mini" aria-label={'Remove ' + d.name} onClick={() => setAsk(d.id)}>Remove</button>}
    </li>)}</ul>
    <Group title="Ways to connect">
      <Way name="Tailscale" text={s.useTailscale ? s.tailscale?.state === 'ready' ? s.tailscale.name! : 'Needs attention' : 'Works away from home'} on={s.useTailscale} via="tailscale" />
      <Way name="Home network" text={s.useLocal ? s.lan ?? 'No network' : 'Works without an account'} on={s.useLocal} via="local" />
      {s.useLocal && <button className="soft" onClick={() => api.send({ do: 'certificateSteps', open: true })}>Certificate steps</button>}
    </Group>
  </>
}
const Way = ({ name, text, on, via }: { name: string; text: string; on: boolean; via: 'tailscale' | 'local' }) =>
  <div className="way"><span>{name}<small title={text}>{text}</small></span><button className="soft mini" onClick={() => api.send(on ? { do: 'showCode', via } : { do: 'use', via })}>{on ? 'Show code' : 'Set up'}</button></div>
