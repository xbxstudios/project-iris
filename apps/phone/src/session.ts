/* One use of the camera, from Start to Stop. */
import {
  applyControls,
  closeCamera,
  NO_ENCODER,
  note,
  openCamera,
  report,
  set,
  setWant,
  track,
  type Want,
  want,
  zoomTo,
} from './camera'
import { connectOnce, disconnect, resume, sendTrack, tune } from './connection'
import { draw } from './controls'
import { $, android, browser, card, dot, hasCamera, reload, standalone } from './page'
import { sheet } from './sheet'

export let running = false
let lock: WakeLockSentinel | null = null

async function awake() {
  try {
    if (!lock || lock.released) lock = await navigator.wakeLock.request('screen')
  } catch {}
}
function release() {
  disconnect()
  closeCamera()
  lock?.release?.().catch(() => {})
  lock = null
}
/** Nothing goes on from here, except with the button. */
export function ended(title: string, text: string, button?: string) {
  running = false
  release()
  $('way').hidden = true
  dot('', 'Not connected')
  card(title, text, button, reload)
}

const nameOf = (e: unknown) => (e as DOMException).name,
  denied = (e: unknown) => nameOf(e) === 'NotAllowedError'
const NO_CAMERA = 'NoCamera',
  elsewhere = `Scan a new code on your PC and open it in ${browser}.`
function cameraError(e: unknown) {
  if (nameOf(e) === NO_CAMERA) {
    set('failed', NO_CAMERA)
    card("This browser can't use the camera", elsewhere)
  } else if (denied(e)) {
    set('denied')
    card(
      'The camera is blocked',
      android
        ? 'Tap the icon beside the address, open Permissions and allow the camera. If it isn’t there, look in the phone’s Settings, Apps, under this browser.'
        : standalone
          ? 'Close the app and open it again, then choose Allow. If it does not ask, check Settings, Apps, Safari, Camera.'
          : 'Open the page menu in the address bar, choose Website Settings and set Camera to Allow. Then try again.',
      'Try again',
      begin,
    )
  } else if (nameOf(e) === NO_ENCODER) {
    set('failed', NO_ENCODER)
    card(
      "This browser can't send the video",
      'Scan a new code on your PC and open it in another browser, such as Chrome.',
    )
  } else {
    set('failed', nameOf(e))
    card("The camera didn't start", 'Close other apps that use the camera, then try again.', 'Try again', begin)
  }
}

/** Applies a request from the PC or from this page. Requests run one after another; only the newest waiting one counts. */
let busy = false,
  later: [Want, boolean?] | null = null
const differs = (a: Want | undefined, b: Want, keys: (keyof Want)[]) => keys.some(k => a?.[k] !== b[k])
export async function change(next: Want, here?: boolean): Promise<void> {
  if (busy) {
    later = [next, here]
    return
  }
  const old = want
  setWant(next)
  if (!running) return
  const reopen =
    !track ||
    track.readyState === 'ended' ||
    (next.lens && next.lens !== track.getSettings().deviceId) ||
    differs(old, next, ['width', 'height', 'fps'])
  if (!reopen && next.zoom != null && !differs(old, next, ['mode', 'maxKbps', 'torch', 'whiteBalanceLocked']))
    return zoomTo(next.zoom, here)
  busy = true
  try {
    if (reopen) {
      await openCamera()
      await sendTrack()
    } else {
      await applyControls()
      draw()
    }
    if (reopen || differs(old, next, ['mode', 'maxKbps'])) await tune()
    note('live')
    report(here)
  } catch (e) {
    cameraError(e)
  } finally {
    busy = false
    if (later) {
      const n = later
      later = null
      await change(...n)
    }
  }
}

export async function begin() {
  $('go').disabled = true
  running = true
  note('starting', null)
  // A preview may never ask for the camera, and never say so either.
  const silent = setTimeout(
    () =>
      card(
        'Allow the camera',
        `Choose Allow when your phone asks. If it doesn’t ask: ${elsewhere}`,
        'Try again',
        reload,
      ),
    5000,
  )
  try {
    if (!hasCamera) throw new DOMException('This browser has no camera', NO_CAMERA)
    await openCamera()
    clearTimeout(silent)
    note('live')
    card('Connecting to your PC', 'One moment.')
  } catch (e) {
    clearTimeout(silent)
    // Tells the PC why there is no picture. If it isn't connected yet, the first report after that does.
    cameraError(e)
  }
  awake()
  connectOnce()
}
$('stop').onclick = () => {
  sheet(false)
  set('stopped')
  running = false
  setTimeout(release, 150)
  dot('', 'Stopped')
  card('Camera stopped', 'Your PC shows a placeholder until you start again.', 'Start camera', begin)
}
addEventListener('visibilitychange', async () => {
  if (!running) return
  if (document.visibilityState === 'hidden') return set('paused')
  awake()
  try {
    if (!track || track.readyState === 'ended' || track.muted) await openCamera()
    note('live')
  } catch (e) {
    return cameraError(e)
  }
  await resume()
})
addEventListener('pagehide', () => {
  if (running) set('paused')
})
