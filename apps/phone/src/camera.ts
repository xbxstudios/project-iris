/* The camera: opening it, its controls, and what the PC is told about it. */
import { canSend, say } from './connection'
import { draw } from './controls'
import { listLenses } from './lenses'
import { $, apple, wait } from './page'
import type { CameraRequest, CameraStatus, Lens, Range } from './protocol'
import { running } from './session'

/** What the camera should do. Until the PC has sent its settings, only size and frame rate are known. */
export type Want = Partial<CameraRequest> & Pick<CameraRequest, 'width' | 'height' | 'fps'>

export let stream: MediaStream | null = null,
  track: MediaStreamTrack | null = null,
  want: Want | undefined,
  lenses: Lens[] = [],
  status: CameraStatus = 'starting'
let detail: string | null = null,
  applied: { zoom?: number; torch?: boolean; wb?: boolean } = {}

/** The name of the error when the browser can't send the only format the PC takes. The PC knows it too. */
export const NO_ENCODER = 'NoH264'
/** The camera that can use every rear lens. Android names no such camera, and asked for any rear one it may open a macro
 *  lens, so there it is the main one. */
const firstLens = () => lenses.find(l => l.kind === 'auto') ?? (apple ? undefined : lenses.find(l => l.kind === 'wide'))

export const setWant = (next: Want) => {
  want = next
}
export const caps = (): MediaTrackCapabilities => track?.getCapabilities?.() || {}
export const lensNow = () => lenses.find(l => l.id === track?.getSettings().deviceId)

function stopTracks() {
  stream?.getTracks().forEach(t => {
    t.onended = null
    t.stop()
  })
}
export function closeCamera() {
  stopTracks()
  track = stream = null
}
export async function openCamera(): Promise<void> {
  const w = (want ||= { width: 1920, height: 1080, fps: 30 })
  if (!(await canSend())) throw new DOMException('This browser has no H.264 encoder', NO_ENCODER)
  // iOS allows one camera at a time, so the old one has to be released first.
  stopTracks()
  const size = { width: { ideal: w.width }, height: { ideal: w.height }, frameRate: { ideal: w.fps } }
  const known = lenses.find(l => l.id === w.lens) ?? (apple ? undefined : firstLens())
  const get = async (v: MediaTrackConstraints) => {
    // Firefox would otherwise cut a wide picture out of an upright one.
    const ask = { audio: false, video: { ...v, ...size, ...(!apple && { resizeMode: { ideal: 'none' } }) } }
    try {
      return await navigator.mediaDevices.getUserMedia(ask)
    } catch (e) {
      // Android can need a moment to let go of the lens before.
      if (apple || !['NotReadableError', 'AbortError'].includes((e as DOMException).name)) throw e
      await wait(500)
      return navigator.mediaDevices.getUserMedia(ask)
    }
  }
  try {
    stream = await get(known ? { deviceId: { exact: known.id } } : { facingMode: { ideal: 'environment' } })
  } catch (e) {
    if (!known || (e as DOMException).name === 'NotAllowedError') throw e
    stream = await get({ facingMode: { ideal: 'environment' } })
  }
  track = stream.getVideoTracks()[0]
  if (!lenses.length) {
    lenses = listLenses(await navigator.mediaDevices.enumerateDevices())
    const first = firstLens(),
      // What another phone or an earlier visit called its lens. Safari then stays on its own choice.
      unknown = !apple && !lenses.some(l => l.id === w.lens)
    if (first && (!w.lens || unknown) && track.getSettings().deviceId !== first.id) {
      want = { ...w, lens: first.id }
      return openCamera()
    }
  }
  try {
    track.contentHint = w.fps > 30 ? 'motion' : 'detail'
  } catch {}
  track.onended = () => {
    if (running) set('paused')
  }
  track.onmute = () => {
    if (running) set('paused')
  }
  track.onunmute = () => {
    if (running) set('live')
  }
  applied = {}
  $('video').srcObject = stream
  $('video').classList.toggle('mirror', !!lensNow()?.front)
  $('video')
    .play()
    .catch(() => {})
  await applyControls()
  draw()
}

/** Asks for each control on its own, so one the lens lacks cannot block the others. Only sends what changed: in Safari
 *  every torch or white balance request rebuilds the capture session, while zoom alone is immediate. */
export async function applyControls() {
  const c = caps(),
    a: MediaTrackConstraintSet[] = []
  if (want?.zoom != null && c.zoom) {
    const zoom = fit(want.zoom, c.zoom)
    if (applied.zoom !== zoom) a.push({ zoom: (applied.zoom = zoom) })
  }
  if (c.torch && (want?.torch || applied.torch)) {
    const torch = !!want?.torch
    if (applied.torch !== torch) a.push({ torch: (applied.torch = torch) })
  }
  if (c.whiteBalanceMode?.includes('manual') && (want?.whiteBalanceLocked || applied.wb)) {
    const wb = !!want?.whiteBalanceLocked
    if (applied.wb !== wb) a.push({ whiteBalanceMode: (applied.wb = wb) ? 'manual' : 'continuous' })
  }
  for (const x of a) await track?.applyConstraints({ advanced: [x] }).catch(() => {})
}
export const fit = (v: number, r: Pick<Range, 'min' | 'max'>) => Math.min(r.max, Math.max(r.min, v))

/** Zoom has its own path past the queue. While one step is on its way, only the newest target is kept. */
let zoomBusy = false
export let zoomNext: number | null = null
export async function zoomTo(v: number, here?: boolean) {
  zoomNext = v
  draw()
  if (zoomBusy) return
  zoomBusy = true
  try {
    while (zoomNext != null && track) {
      const r = caps().zoom,
        z = r && fit(zoomNext, r),
        on: MediaStreamTrack = track
      zoomNext = null
      if (z) {
        applied.zoom = z
        await on.applyConstraints({ advanced: [{ zoom: z }] }).catch(() => {})
      }
    }
  } finally {
    zoomBusy = false
    report(here)
    draw()
  }
}
export const zoomHere = (zoom: number) => {
  want = { ...want!, zoom }
  zoomTo(zoom, true)
}
export const toggleTorch = () => {
  want = { ...want!, torch: !want!.torch }
  draw()
  applyControls().then(() => report(true))
}

/** `chosenHere`: the user changed something on this page, not on the PC. */
export function report(chosenHere = false) {
  const s: MediaTrackSettings = track?.getSettings?.() || {},
    c = caps()
  say({
    t: 'camera',
    chosenHere,
    status,
    detail,
    lenses,
    lens: s.deviceId ?? null,
    zoomRange: c.zoom ? { min: c.zoom.min, max: c.zoom.max, step: c.zoom.step || 0.1 } : null,
    zoom: s.zoom ?? null,
    torchAvailable: !!c.torch,
    torch: !!s.torch,
    whiteBalanceLock: !!c.whiteBalanceMode?.includes('manual'),
    whiteBalanceLocked: s.whiteBalanceMode === 'manual',
    width: s.width || 0,
    height: s.height || 0,
    fps: s.frameRate || 0,
  })
}
/** Remembers the state without telling the PC. Without `why`, the last reason stays. */
export function note(now: CameraStatus, why = detail) {
  status = now
  detail = why
}
export function set(now: CameraStatus, why: string | null = null) {
  note(now, why)
  report()
}
