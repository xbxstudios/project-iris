/* The connection to the PC: messages over a WebSocket, the picture over WebRTC. */
import { report, status, stream, track, want } from './camera'
import { goLive } from './controls'
import { card, dot, reload, wait } from './page'
import { type ClientMsg, PROTOCOL, type ServerMsg } from './protocol'
import { change, ended, running } from './session'

let ws: WebSocket | null = null,
  pc: RTCPeerConnection | null = null,
  tries = 0,
  media = 0,
  /** The PC gave up on the picture, which `pc` may only notice much later. */
  broken = false

export const say = (m: ClientMsg) => {
  if (ws?.readyState === 1) ws.send(JSON.stringify(m))
}
/** Only for calls, which follow the PC's welcome. That brings the bitrate. */
const limits = () => ({ maxBitrate: want!.maxKbps! * 1000, maxFramerate: want!.fps })
export async function tune() {
  const s = pc?.getSenders()[0]
  if (!s) return
  const p = s.getParameters()
  if (!p.encodings?.length) return
  Object.assign(p.encodings[0], limits())
  // Call and Remote keep motion smooth on a slow link. Studio keeps every pixel.
  p.degradationPreference = want!.mode === 'studio' ? 'maintain-resolution' : 'maintain-framerate'
  await s.setParameters(p).catch(() => {})
}
/** Sends the picture of a camera that was opened anew, without a new call. */
export const sendTrack = async () => {
  await pc?.getSenders()[0]?.replaceTrack(track)
}
const h264Of = (x: typeof RTCRtpSender | typeof RTCRtpReceiver) =>
  (x.getCapabilities('video')?.codecs ?? []).filter(k => /h264/i.test(k.mimeType))
/** Android's encoder belongs to the phone, not to the browser. Some have none, and Chrome may need a moment to find it. */
export async function canSend() {
  for (let i = 0; i < 10; i++) {
    if (h264Of(RTCRtpSender).length) return true
    await wait(200)
  }
  return false
}
async function call() {
  const me = ++media
  broken = false
  pc?.close()
  const c = (pc = new RTCPeerConnection())
  const x = c.addTransceiver(track!, { direction: 'sendonly', streams: [stream!], sendEncodings: [limits()] })
  const all = RTCRtpSender.getCapabilities('video')!.codecs,
    high = (k: RTCRtpCodec) => Number(/=640/.test(k.sdpFmtpLine ?? '')),
    h264 = h264Of(RTCRtpSender).sort((a, b) => high(b) - high(a))
  try {
    x.setCodecPreferences?.([...h264, ...all.filter(k => /rtx/i.test(k.mimeType))])
  } catch {
    // Some browsers only take what they can also receive. The PC answers with H.264 in any case.
  }
  c.onconnectionstatechange = () => {
    if (me === media && c.connectionState === 'failed') retryMedia()
  }
  await tune()
  await c.setLocalDescription()
  await Promise.race([
    new Promise<void>(r => {
      const f = () => {
        if (c.iceGatheringState === 'complete') r()
      }
      c.onicegatheringstatechange = f
      f()
    }),
    wait(1500),
  ])
  if (me === media) say({ t: 'offer', sdp: c.localDescription!.sdp })
}
let mediaT: ReturnType<typeof setTimeout> | undefined
const retryMedia = () => {
  broken = true
  clearTimeout(mediaT)
  mediaT = setTimeout(() => {
    if (running && ws?.readyState === 1 && document.visibilityState === 'visible') call()
  }, 1000)
}
// Without a starting value the bitrate begins near 0.3 Mbit/s and needs many seconds to climb.
const boost = (sdp: string) =>
  sdp.replace(/(a=fmtp:\d+ (?!apt=)[^\r\n]*)/g, `$1;x-google-start-bitrate=${want?.startKbps}`)

function connect() {
  clearTimeout(mediaT)
  const w = (ws = new WebSocket(`wss://${location.host}/api/v1/session`))
  const giveUp = setTimeout(() => w.close(), 8000)
  w.onopen = () => say({ t: 'hello', protocol: PROTOCOL, client: { kind: 'web', version: '1' } })
  w.onmessage = async e => {
    if (w !== ws) return
    const m: ServerMsg = JSON.parse(e.data)
    if (m.t === 'welcome') {
      clearTimeout(giveUp)
      tries = 0
      dot('ok', 'Connected')
      const lens = m.want.lens ?? want?.lens
      await change({ ...m.want, lens })
      if (status === 'live') {
        await call()
        goLive()
      }
    } else if (m.t === 'answer')
      await pc
        ?.setRemoteDescription({ type: 'answer', sdp: boost(m.sdp) })
        .then(tune)
        .catch(retryMedia)
    else if (m.t === 'want') change(m)
    else if (m.t === 'error' && m.code === 'unsupportedProtocol')
      ended('Reload to continue', 'The app on your PC was updated. ' + m.message, 'Reload')
    else if (m.t === 'error' && m.code === 'mediaFailed') retryMedia()
    else if (m.t === 'bye' && m.reason === 'revoked')
      ended('This phone was removed', 'Scan a new code on your PC to use it again.')
    else if (m.t === 'bye' && m.reason === 'replaced')
      ended('Another phone took over', 'You can switch back to this one.', 'Use this phone')
  }
  w.onclose = () => {
    clearTimeout(giveUp)
    if (w !== ws || !running) return
    pc?.close()
    pc = null
    dot('warn', 'Reconnecting')
    // Before the first picture there is nothing else on screen that says so. It still goes on by itself.
    if (tries === 1 && status === 'live' && document.body.dataset.view === 'start')
      card(
        'Can’t reach your PC',
        'Check that the app is open there and both use the same network.',
        'Try again',
        reload,
      )
    setTimeout(
      () => {
        if (running && w === ws && document.visibilityState === 'visible') connect()
      },
      Math.min(5000, 400 * 2 ** tries++),
    )
  }
}
const closed = () => !ws || ws.readyState > 1
/** After the camera was started. */
export function connectOnce() {
  if (closed()) connect()
  else if (status === 'live') {
    report()
    call().then(goLive)
  }
}
/** After the page was in the background. */
export async function resume() {
  if (closed()) {
    tries = 0
    connect()
  } else {
    report()
    if (broken || !pc || !['connected', 'connecting', 'new'].includes(pc.connectionState)) call()
    else await sendTrack()
  }
}
export function disconnect() {
  media++
  const w = ws
  ws = null
  w?.close()
  pc?.close()
  pc = null
}
