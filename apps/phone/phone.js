// The phone side of protocol version 1. See crates/iris-core/src/protocol.rs for the messages.
'use strict'
const PROTOCOL = 1, $ = id => document.getElementById(id), wait = ms => new Promise(r => setTimeout(r, ms))
const LABELS = { 'back triple camera': 'Auto', 'back dual wide camera': 'Dual wide', 'back dual camera': 'Dual', 'back ultra wide camera': 'Ultra wide', 'back camera': 'Wide', 'back telephoto camera': 'Telephoto', 'front camera': 'Front' }
let stream, track, ws, pc, want, lenses = [], lock, running = false, tries = 0, media = 0, status = 'starting', detail

/* What the user sees */
const dot = (c, t) => { $('dot').className = c; $('status').textContent = t }
function card(title, text, button, act) {
  document.body.dataset.view = 'start'; $('digits').hidden = true; $('title').textContent = title; $('text').textContent = text
  $('go').hidden = !button; $('go').disabled = false; $('go').textContent = button || ''; $('go').onclick = act
}
const start = () => card('Use this iPhone as a camera', 'Safari will ask for the camera. Video goes straight to your PC and nowhere else.', 'Start camera', begin)
const ended = (t, p) => { running = false; release(); dot('', 'Not connected'); card(t, p) }

/* Pairing: the code in the link is used up once, then the PC decides. */
async function pair(token) {
  history.replaceState(null, '', '/') // keeps the used code out of bookmarks and history
  card('Connecting to your PC', 'One moment.'); dot('warn', 'Pairing')
  const model = /iPad/.test(navigator.userAgent) ? 'iPad' : /iPhone/.test(navigator.userAgent) ? 'iPhone' : 'Phone'
  const r = await fetch('/api/v1/pair', { method: 'POST', headers: { authorization: 'Pair ' + token, 'content-type': 'application/json' }, body: JSON.stringify({ protocol: PROTOCOL, name: model }) })
  if (!r.ok) return ended('This code no longer works', 'Scan the new code on your PC. Each code works once.')
  const { digits } = await r.json()
  card('Allow this phone on your PC', 'Check that your PC shows the same number, then choose Allow there.')
  $('digits').replaceChildren(...[...digits].map(d => Object.assign(document.createElement('b'), { textContent: d }))); $('digits').hidden = false
  for (;;) {
    let q
    try { q = await fetch('/api/v1/pair') } catch { await wait(1000); continue }
    if (q.status === 202) continue
    if (!q.ok) return ended('Not allowed', 'The request was rejected or took too long. Scan a new code to try again.')
    dot('ok', 'Paired'); return start()
  }
}

/* Camera */
const caps = () => track?.getCapabilities?.() || {}
const isFront = l => /front|user/i.test(l)
async function openCamera() {
  const w = want ||= { width: 1920, height: 1080, fps: 30 }
  // iOS allows one camera at a time, so the old one has to be released first.
  stream?.getTracks().forEach(t => { t.onended = null; t.stop() })
  const size = { width: { ideal: w.width }, height: { ideal: w.height }, frameRate: { ideal: w.fps } }
  const known = lenses.find(l => l.id === w.lens)
  const get = v => navigator.mediaDevices.getUserMedia({ audio: false, video: { ...v, ...size } })
  try { stream = await get(known ? { deviceId: { exact: known.id } } : { facingMode: { ideal: 'environment' } }) }
  catch (e) { if (!known || e.name === 'NotAllowedError') throw e; stream = await get({ facingMode: { ideal: 'environment' } }) }
  track = stream.getVideoTracks()[0]
  if (!lenses.length) {
    lenses = (await navigator.mediaDevices.enumerateDevices()).filter(d => d.kind === 'videoinput' && !/desk view/i.test(d.label))
      .map((d, i) => ({ id: d.deviceId, label: LABELS[d.label.toLowerCase()] || d.label || 'Camera ' + (i + 1), front: isFront(d.label) }))
    // Prefer the camera that can use every rear lens.
    const auto = lenses.find(l => l.label === 'Auto')
    if (auto && !w.lens && track.getSettings().deviceId !== auto.id) { want = { ...w, lens: auto.id }; return openCamera() }
  }
  try { track.contentHint = w.fps > 30 ? 'motion' : 'detail' } catch {}
  track.onended = () => { if (running) set('paused') }
  track.onmute = () => { if (running) set('paused') }
  track.onunmute = () => { if (running) set('live') }
  $('video').srcObject = stream; $('video').play().catch(() => {})
  await applyControls()
  drawLenses()
}
/** Asks for each control on its own, so one the lens lacks cannot block the others. */
async function applyControls() {
  const c = caps(), a = []
  if (want?.zoom != null && c.zoom) a.push({ zoom: Math.min(c.zoom.max, Math.max(c.zoom.min, want.zoom)) })
  if (c.torch) a.push({ torch: !!want?.torch })
  if (c.whiteBalanceMode?.includes('manual')) a.push({ whiteBalanceMode: want?.whiteBalanceLocked ? 'manual' : 'continuous' })
  for (const x of a) await track.applyConstraints({ advanced: [x] }).catch(() => {})
}
function report() {
  const s = track?.getSettings?.() || {}, c = caps()
  say({ t: 'camera', status, detail, lenses, lens: s.deviceId ?? null, zoomRange: c.zoom ? { min: c.zoom.min, max: c.zoom.max, step: c.zoom.step || .1 } : null, zoom: s.zoom ?? null,
    torchAvailable: !!c.torch, torch: !!s.torch, whiteBalanceLock: !!c.whiteBalanceMode?.includes('manual'), whiteBalanceLocked: s.whiteBalanceMode === 'manual',
    width: s.width || 0, height: s.height || 0, fps: s.frameRate || 0 })
}
function set(s, d) { status = s; detail = d; report() }
function drawLenses() {
  const cur = track?.getSettings().deviceId
  $('lenses').hidden = lenses.length < 2
  $('lenses').replaceChildren(...lenses.map(l => { const b = document.createElement('button'); b.setAttribute('role', 'radio'); b.setAttribute('aria-checked', String(l.id === cur)); b.textContent = l.label; b.onclick = () => change({ ...want, lens: l.id }); return b }))
}
const denied = e => e.name === 'NotAllowedError'
function cameraError(e) {
  if (denied(e)) { set('denied'); card('Safari blocked the camera', 'Open the page menu in the address bar, choose Website Settings and set Camera to Allow. Then try again.', 'Try again', begin) }
  else { set('failed', e.name); card("The camera didn't start", 'Close other apps that use the camera, then try again.', 'Try again', begin) }
}
/** Applies a request from the PC or from this page. Requests run one after another; only the newest waiting one counts. */
let busy = false, later
async function change(next) {
  if (busy) { later = next; return }
  busy = true
  const old = want; want = next
  try {
    if (!running) return
    const reopen = !track || track.readyState === 'ended' || next.lens && next.lens !== track.getSettings().deviceId || ['width', 'height', 'fps'].some(k => old?.[k] !== next[k])
    if (reopen) { await openCamera(); await pc?.getSenders()[0]?.replaceTrack(track) } else await applyControls()
    await tune(); status = 'live'; report()
  } catch (e) { cameraError(e) } finally { busy = false; if (later) { const n = later; later = null; change(n) } }
}

/* Connection */
const say = m => { if (ws?.readyState === 1) ws.send(JSON.stringify(m)) }
async function tune() {
  const s = pc?.getSenders()[0]; if (!s) return
  const p = s.getParameters(); if (!p.encodings?.length) return
  p.encodings[0].maxBitrate = want.maxKbps * 1000; p.encodings[0].maxFramerate = want.fps
  // Call and Remote keep motion smooth on a slow link. Studio keeps every pixel.
  p.degradationPreference = want.mode === 'studio' ? 'maintain-resolution' : 'maintain-framerate'
  await s.setParameters(p).catch(() => {})
}
async function call() {
  const me = ++media
  pc?.close(); const c = pc = new RTCPeerConnection()
  const x = c.addTransceiver(track, { direction: 'sendonly', streams: [stream], sendEncodings: [{ maxBitrate: want.maxKbps * 1000, maxFramerate: want.fps }] })
  const all = RTCRtpSender.getCapabilities('video').codecs, h264 = all.filter(k => /h264/i.test(k.mimeType)).sort((a, b) => /=640/.test(b.sdpFmtpLine) - /=640/.test(a.sdpFmtpLine))
  x.setCodecPreferences?.([...h264, ...all.filter(k => /rtx/i.test(k.mimeType))])
  c.onconnectionstatechange = () => { if (me === media && c.connectionState === 'failed') retryMedia() }
  await tune()
  await c.setLocalDescription()
  await Promise.race([new Promise(r => { const f = () => c.iceGatheringState === 'complete' && r(); c.onicegatheringstatechange = f; f() }), wait(1500)])
  if (me === media) say({ t: 'offer', sdp: c.localDescription.sdp })
}
let mediaT; const retryMedia = () => { clearTimeout(mediaT); mediaT = setTimeout(() => { if (running && ws?.readyState === 1 && document.visibilityState === 'visible') call() }, 1000) }
// Without a starting value the bitrate begins near 0.3 Mbit/s and needs many seconds to climb.
const boost = sdp => sdp.replace(/(a=fmtp:\d+ (?!apt=)[^\r\n]*)/g, `$1;x-google-start-bitrate=${want.startKbps}`)
function connect() {
  clearTimeout(mediaT)
  const w = ws = new WebSocket(`wss://${location.host}/api/v1/session`)
  const giveUp = setTimeout(() => w.close(), 8000)
  w.onopen = () => say({ t: 'hello', protocol: PROTOCOL, client: { kind: 'web', version: '1' } })
  w.onmessage = async e => {
    if (w !== ws) return
    const m = JSON.parse(e.data)
    if (m.t === 'welcome') { clearTimeout(giveUp); tries = 0; dot('ok', 'Connected'); const lens = m.want.lens ?? want?.lens; await change({ ...m.want, lens }); if (status === 'live') { await call(); document.body.dataset.view = 'live' } }
    else if (m.t === 'answer') await pc.setRemoteDescription({ type: 'answer', sdp: boost(m.sdp) }).then(tune).catch(retryMedia)
    else if (m.t === 'want') change(m)
    else if (m.t === 'error' && m.code === 'unsupportedProtocol') ended('Reload this page', 'The app on your PC was updated. ' + m.message)
    else if (m.t === 'error' && m.code === 'mediaFailed') retryMedia()
    else if (m.t === 'bye' && m.reason === 'revoked') ended('This phone was removed', 'Scan a new code on your PC to use it again.')
    else if (m.t === 'bye' && m.reason === 'replaced') ended('Another phone took over', 'Reload this page to switch back to this one.')
  }
  w.onclose = () => {
    clearTimeout(giveUp); if (w !== ws || !running) return
    pc?.close(); pc = null; dot('warn', 'Reconnecting')
    setTimeout(() => { if (running && w === ws && document.visibilityState === 'visible') connect() }, Math.min(5000, 400 * 2 ** tries++))
  }
}
async function awake() { try { if (!lock || lock.released) lock = await navigator.wakeLock.request('screen') } catch {} }
function release() { media++; const w = ws; ws = null; w?.close(); pc?.close(); pc = null; stream?.getTracks().forEach(t => { t.onended = null; t.stop() }); track = stream = null; lock?.release?.().catch(() => {}); lock = null }

async function begin() {
  $('go').disabled = true; running = true; status = 'starting'; detail = undefined
  try { await openCamera(); status = 'live' } catch (e) {
    // Tell the PC why there is no picture before stopping here.
    status = denied(e) ? 'denied' : 'failed'; detail = e.name; cameraError(e)
  }
  awake(); connectOnce()
}
const connectOnce = () => { if (!ws || ws.readyState > 1) connect(); else if (status === 'live') { report(); call().then(() => document.body.dataset.view = 'live') } }
$('stop').onclick = () => { set('stopped'); running = false; setTimeout(release, 150); dot('', 'Stopped'); card('Camera stopped', 'Your PC shows a placeholder until you start again.', 'Start camera', begin) }
addEventListener('visibilitychange', async () => {
  if (!running) return
  if (document.visibilityState === 'hidden') return set('paused')
  awake()
  try { if (!track || track.readyState === 'ended' || track.muted) await openCamera(); status = 'live' } catch (e) { return cameraError(e) }
  if (!ws || ws.readyState > 1) { tries = 0; connect() } else { report(); if (!['connected', 'connecting', 'new'].includes(pc?.connectionState)) call(); else await pc.getSenders()[0]?.replaceTrack(track) }
})
addEventListener('pagehide', () => { if (running) set('paused') })

const token = location.pathname.match(/^\/pair\/([0-9a-f]+)$/)?.[1]
if (token) pair(token).catch(() => ended("Can't reach your PC", 'Check that the phone is on the same network, then scan the code again.'))
else { start(); navigator.permissions?.query({ name: 'camera' }).then(p => { if (p.state === 'granted') begin() }).catch(() => {}) }
