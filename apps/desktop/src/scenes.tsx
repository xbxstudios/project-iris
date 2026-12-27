import { useEffect, useState } from 'react'
import { api, type Camera, type Lens, type Look, type State, type Thumb } from './api'
import { Icon, NameField, Radios, Row } from './controls'
import { nine, range, type Keys } from './keys'
import { PLAIN, region, toned } from './look'

/** Everything about the picture under one name. Presets hold only the color. */
export type Scene = {
  id: string
  name: string
  look: Look
  /** The whole lens, because another phone has other ids. */
  lens: Lens | null
  zoom: number | null
  /** What it looked like when it was saved, as a data URL. */
  picture: string | null
}

/** What a scene means on the connected phone. `missing` is a lens it doesn't have, `lens` then the closest one. */
export type Target = { lens: Lens | null; zoom: number | null; missing: Lens | null }
export function target({ lens: want, zoom }: Pick<Scene, 'lens' | 'zoom'>, lenses: Lens[]): Target {
  if (!want || !lenses.length) return { lens: null, zoom, missing: null }
  const side = lenses.filter(l => l.front === want.front),
    // Kind "other" says nothing about a lens, so there the name has to fit.
    same =
      lenses.find(l => l.id === want.id) ??
      side.find(l => l.kind === want.kind && (l.kind !== 'other' || l.label === want.label)),
    lens = same ?? side.find(l => l.kind === 'auto') ?? side.find(l => l.kind === 'wide') ?? side[0] ?? null,
    missing = same ? null : want
  if (!lens) return { lens, zoom: null, missing }
  // Each lens counts its zoom from 1, so the same view needs another number on another lens.
  if (want.factor && lens.factor) return { lens, zoom: zoom && (zoom * want.factor) / lens.factor, missing }
  return { lens, zoom: same ? zoom : 1, missing }
}

const lensNow = (s: State) => s.camera?.lenses.find(l => l.id === (s.want.lens ?? s.camera?.lens)) ?? null
const zoomNow = (s: State) =>
  // Right after choosing a lens, the reported zoom still belongs to the one before.
  s.want.zoom ?? (s.want.lens && s.want.lens !== s.camera?.lens ? null : (s.camera?.zoom ?? null))
const limited = (v: number, c: Camera | null) =>
  c?.zoomRange ? Math.min(c.zoomRange.max, Math.max(c.zoomRange.min, v)) : v

/** The camera is where the scene wants it, as far as this phone can. */
function sameCamera(t: Target, s: State) {
  const zoom = zoomNow(s)
  return (
    (!t.lens || t.lens.id === lensNow(s)?.id) &&
    (t.zoom == null || zoom == null || Math.abs(limited(t.zoom, s.camera) - limited(zoom, s.camera)) < 0.05)
  )
}
const sameLook = (a: Look, b: Look) => (Object.keys(PLAIN) as (keyof Look)[]).every(k => a[k] === b[k])

/** The cropped, mirrored and colored picture, small enough to keep with the settings. */
function picture(t: Thumb, l: Look): string | null {
  const whole = document.createElement('canvas'),
    part = document.createElement('canvas'),
    r = region(l, t.width / t.height)
  whole.width = t.width
  whole.height = t.height
  part.width = Math.max(1, Math.round(r.w * t.width))
  part.height = Math.max(1, Math.round(r.h * t.height))
  const g = part.getContext('2d')
  if (!g) return null
  whole.getContext('2d')?.putImageData(toned(t, l), 0, 0)
  if (l.mirror) g.setTransform(-1, 0, 0, 1, part.width, 0)
  g.drawImage(whole, -r.x * t.width, -r.y * t.height)
  return part.toDataURL('image/jpeg', 0.8)
}

/** Puts the camera where the scene wants it, and gives the line to show. */
export function send(x: Scene, s: State): string {
  const t = target(x, s.camera?.lenses ?? [])
  if (t.lens || t.zoom != null) api.send({ do: 'camera', lens: t.lens?.id, zoom: t.zoom ?? undefined })
  if (!t.missing) return x.name
  return t.lens ? `${x.name}, with ${t.lens.label} instead of ${t.missing.label}` : `${x.name}, without its lens`
}

type Props = {
  s: State
  look: Look
  scenes: Scene[]
  /** The one used last. It stays chosen while its settings are changed. */
  scene: string | null
  setScenes(all: Scene[], now: string | null): void
  useScene(x: Scene): void
  keys: Keys
  say(t: string): void
}
export function ScenesPanel({ s, look, scenes, scene, setScenes, useScene, keys, say }: Props) {
  const caps = nine('scene').map(a => keys[a]),
    cap = range(keys, 'scene') ?? caps[0]
  const [fresh, setFresh] = useState<string | null>(null),
    [ask, setAsk] = useState<string | null>(null)
  const at = scenes.findIndex(x => x.id === scene),
    now: Scene | undefined = scenes[at],
    t = now && target(now, s.camera?.lenses ?? []),
    changed = !!t && !(sameLook(now.look, look) && sameCamera(t, s))
  // Only right after saving. Coming back to the scene later must leave the number keys free.
  useEffect(() => {
    if (fresh && fresh === now?.id) setFresh(null)
  }, [fresh, now?.id])
  const shot = async () => {
    const p = await api.thumb().catch(() => null)
    return p && picture(p, look)
  }
  const camera = { lens: lensNow(s), zoom: zoomNow(s) }
  const add = async () => {
    let n = 1
    while (scenes.some(x => x.name === 'Scene ' + n)) n++
    const x: Scene = { id: Date.now().toString(36), name: 'Scene ' + n, look, ...camera, picture: await shot() }
    setScenes([...scenes, x], x.id)
    setFresh(x.id)
    say('Saved as ' + x.name)
  }
  const edit = (x: Scene, p: Partial<Scene>) =>
    setScenes(
      scenes.map(o => (o.id === x.id ? { ...o, ...p } : o)),
      x.id,
    )
  const update = async (x: Scene, t: Target) => {
    // With a replacement lens, only what was really changed goes in. The scene keeps its own lens for the right phone.
    const keep = t.missing && sameCamera(t, s)
    edit(x, { look, ...(!keep && camera), picture: await shot() })
    say(x.name + ' updated')
  }
  const zoom = t?.zoom != null && t.lens ? ` · ${(t.zoom * (t.lens.factor ?? 1)).toFixed(1)}×` : ''
  return (
    <>
      <h2>
        Scenes
        <button className="soft mini" disabled={!!now && !changed} onClick={add}>
          Save current
        </button>
      </h2>
      {!scenes.length && (
        <div className="card">
          <Row icon="Scenes" title="Save the whole picture" note="Crop, lens, zoom and color" />
          {cap && (
            <Row icon="Keys" title="Switch with one key">
              <kbd>{cap}</kbd>
            </Row>
          )}
        </div>
      )}
      {!!scenes.length && (
        <Radios
          kind="looks"
          label="Scenes"
          value={at}
          onChange={i => useScene(scenes[i])}
          options={scenes.map((x, i) => ({
            value: i,
            label: (
              <span className="look scene">
                <div>
                  {x.picture ? <img src={x.picture} alt="" /> : <Icon name="Scenes" big />}
                  {caps[i] && <kbd>{caps[i]}</kbd>}
                </div>
                <span>{x.name}</span>
              </span>
            ),
          }))}
        />
      )}
      {t && (
        <div className="edit" key={now.id}>
          <NameField
            label="Scene name"
            name={now.name}
            fresh={fresh === now.id}
            onChange={name => edit(now, { name })}
          />
          {t.missing ? (
            <small>
              No {t.missing.label} on this phone{t.lens && `, using ${t.lens.label}`}
            </small>
          ) : (
            t.lens && (
              <small>
                {t.lens.label}
                {zoom}
              </small>
            )
          )}
          {ask === now.id ? (
            <div className="btns">
              <button
                className="soft mini danger"
                autoFocus
                onClick={() =>
                  setScenes(
                    scenes.filter(x => x !== now),
                    null,
                  )
                }
              >
                Delete scene
              </button>
              <button className="soft mini" onClick={() => setAsk(null)}>
                Keep
              </button>
            </div>
          ) : (
            <div className="btns">
              <button className="soft mini" disabled={!changed} onClick={() => update(now, t)}>
                Update
              </button>
              <button className="soft mini" onClick={() => setAsk(now.id)}>
                Delete
              </button>
            </div>
          )}
        </div>
      )}
    </>
  )
}
