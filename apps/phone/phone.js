// The phone side of protocol version 1. See crates/iris-core/src/protocol.rs for the messages.
'use strict'
const PROTOCOL = 1,
  $ = id => document.getElementById(id),
  wait = ms => new Promise(r => setTimeout(r, ms))
let stream,
  track,
  ws,
  pc,
  want,
  lenses = [],
  lock,
  running = false,
  tries = 0,
  media = 0,
  status = 'starting',
  detail,
  applied = {}

/* What the user sees */
const calm = matchMedia('(prefers-reduced-motion:reduce)')
const dot = (c, t) => {
  $('dot').className = c
  $('status').textContent = t
}
function card(title, text, button, act) {
  // A new message arrives instead of being swapped in place. Less movement: only fades.
  if ($('title').textContent !== title)
    $('words').animate(
      [
        { opacity: 0, transform: calm.matches ? 'none' : 'translateY(8px)' },
        { opacity: 1, transform: 'none' },
      ],
      { duration: 260, easing: 'cubic-bezier(.23,1,.32,1)' },
    )
  document.body.dataset.view = 'start'
  $('digits').hidden = true
  $('mark').hidden = false
  $('title').textContent = title
  $('text').textContent = text
  $('go').hidden = !button
  $('go').disabled = false
  $('go').textContent = button || ''
  $('go').onclick = act
  $('steps').hidden = $('more').hidden = true
}
const more = (text, act) => {
  $('more').hidden = false
  $('more').textContent = text
  $('more').onclick = act
}
/** How far the first connection is. The last step is the camera; at home, trusting the PC came first. */
let guided = false
function way(at) {
  const n = guided ? 3 : 2,
    now = n - 2 + at
  $('way').hidden = false
  $('way').setAttribute('aria-label', `Step ${now + 1} of ${n}`)
  while ($('way').children.length < n) $('way').append(document.createElement('i'))
  ;[...$('way').children].forEach((x, i) => (x.className = i < now ? 'done' : i === now ? 'now' : ''))
}
const reload = () => location.reload()

/* Home Screen app. iOS gives it cookies of its own, so a remembered phone makes a link the app can start from. */
const standalone = navigator.standalone === true || matchMedia('(display-mode: standalone)').matches,
  home = document.body.dataset.home
function guide() {
  card('Add to Home Screen', 'It then opens full screen, like an app.')
  more('Not now', () => location.replace('/'))
  $('steps').hidden = false
  $('mark').hidden = true
}
async function claim() {
  if (!standalone) return ended('Open this from the Home Screen', 'This link only starts the Home Screen app.')
  card('Connecting to your PC', 'One moment.')
  const r = await fetch('/api/v1/install', {
    method: 'POST',
    headers: { authorization: 'Pair ' + location.pathname.split('/')[2] },
  })
  if (!r.ok)
    return ended(
      'This icon no longer works',
      'Remove it from the Home Screen. Then open the page in Safari and add it again.',
    )
  ready()
}
function ready() {
  start()
  if (standalone) navigator.serviceWorker?.register('/worker.js').catch(() => {})
  navigator.permissions
    ?.query({ name: 'camera' })
    .then(p => {
      if (p.state === 'granted') begin()
    })
    .catch(() => {})
}
const start = first => {
  card(
    first ? 'Last step: your camera' : 'Use this iPhone as a camera',
    'Your iPhone will ask for the camera. Video goes straight to your PC and nowhere else.',
    'Start camera',
    begin,
  )
  if (!standalone && 'standalone' in navigator)
    more('Add to Home Screen', () => {
      location.href = '/install'
    })
}
const ended = (t, p, button) => {
  running = false
  release()
  $('way').hidden = true
  dot('', 'Not connected')
  card(t, p, button, reload)
}

/* Pairing: the code in the link is used up once, then the PC decides. */
async function pair(token) {
  guided = location.hash === '#guided'
  way(0)
  history.replaceState(null, '', '/') // keeps the used code out of bookmarks and history
  card('Connecting to your PC', 'One moment.')
  dot('warn', 'Pairing')
  const model = /iPad/.test(navigator.userAgent) ? 'iPad' : /iPhone/.test(navigator.userAgent) ? 'iPhone' : 'Phone'
  const r = await fetch('/api/v1/pair', {
    method: 'POST',
    headers: { authorization: 'Pair ' + token, 'content-type': 'application/json' },
    body: JSON.stringify({ protocol: PROTOCOL, name: model }),
  })
  if (!r.ok) return ended('This code no longer works', 'Scan the new code on your PC. Each code works once.')
  const { digits } = await r.json()
  card('Allow this phone on your PC', 'Check that your PC shows the same number, then choose Allow there.')
  $('digits').replaceChildren(...[...digits].map(d => Object.assign(document.createElement('b'), { textContent: d })))
  $('digits').hidden = false
  $('mark').hidden = true
  for (;;) {
    let q
    try {
      q = await fetch('/api/v1/pair')
    } catch {
      await wait(1000)
      continue
    }
    if (q.status === 202) continue
    if (!q.ok) return ended('Not allowed', 'The request was rejected or took too long. Scan a new code to try again.')
    dot('ok', 'Paired')
    way(1)
    return start(true)
  }
}

/* Camera */
const caps = () => track?.getCapabilities?.() || {}

/** Safari only gives names, so kind and magnification come from those. Works for the names iOS uses in English; others stay plain. */
function classify(d) {
  const n = d.label.toLowerCase(),
    c = d.getCapabilities?.() || {},
    front = c.facingMode?.includes('user') || /front/.test(n)
  const kind = front
    ? 'front'
    : /triple|dual/.test(n)
      ? 'auto'
      : /ultra wide/.test(n)
        ? 'ultraWide'
        : /telephoto/.test(n)
          ? 'telephoto'
          : n === 'back camera'
            ? 'wide'
            : 'other'
  const label =
    { front: 'Front', auto: 'Auto', ultraWide: 'Ultra wide', wide: 'Main', telephoto: 'Telephoto' }[kind] ||
    d.label ||
    'Camera'
  return {
    id: d.deviceId,
    label,
    front,
    kind,
    factor: { front: 1, auto: 1, ultraWide: 0.5, wide: 1, telephoto: tele() }[kind] ?? null,
    rank: /triple/.test(n) ? 3 : /dual wide/.test(n) ? 2 : 1,
  }
}
/** Safari hides the model. Screen size settles the telephoto lens on some; elsewhere no number is better than a wrong one. */
function tele() {
  const s = [screen.width, screen.height].sort((a, b) => a - b).join('x')
  if (s === '393x852') return 3 // 14 Pro, 15 Pro
  if (s === '430x932') return document.createElement('video').canPlayType('video/mp4; codecs="av01.0.05M.08"') ? 5 : 3 // 15 Pro Max decodes AV1, 14 Pro Max doesn't
  return null
}
const ORDER = ['auto', 'ultraWide', 'wide', 'telephoto', 'other', 'front']
function listLenses(devices) {
  const all = devices.filter(d => d.kind === 'videoinput' && !/desk view/i.test(d.label)).map(classify)
  // Phones offer several combined cameras. The one with the most lenses covers the others.
  const best = Math.max(0, ...all.filter(l => l.kind === 'auto').map(l => l.rank))
  return all
    .filter(l => l.kind !== 'auto' || l.rank === best)
    .sort((a, b) => ORDER.indexOf(a.kind) - ORDER.indexOf(b.kind))
    .map(({ rank, ...l }) => l)
}
const lensNow = () => lenses.find(l => l.id === track?.getSettings().deviceId)
async function openCamera() {
  const w = (want ||= { width: 1920, height: 1080, fps: 30 })
  // iOS allows one camera at a time, so the old one has to be released first.
  stream?.getTracks().forEach(t => {
    t.onended = null
    t.stop()
  })
  const size = { width: { ideal: w.width }, height: { ideal: w.height }, frameRate: { ideal: w.fps } }
  const known = lenses.find(l => l.id === w.lens)
  const get = v => navigator.mediaDevices.getUserMedia({ audio: false, video: { ...v, ...size } })
  try {
    stream = await get(known ? { deviceId: { exact: known.id } } : { facingMode: { ideal: 'environment' } })
  } catch (e) {
    if (!known || e.name === 'NotAllowedError') throw e
    stream = await get({ facingMode: { ideal: 'environment' } })
  }
  track = stream.getVideoTracks()[0]
  if (!lenses.length) {
    lenses = listLenses(await navigator.mediaDevices.enumerateDevices())
    // Prefer the camera that can use every rear lens.
    const auto = lenses.find(l => l.kind === 'auto')
    if (auto && !w.lens && track.getSettings().deviceId !== auto.id) {
      want = { ...w, lens: auto.id }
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
async function applyControls() {
  const c = caps(),
    a = []
  const add = (key, value, make) => {
    if (applied[key] !== value) {
      applied[key] = value
      a.push(make(value))
    }
  }
  if (want?.zoom != null && c.zoom) add('zoom', fit(want.zoom, c.zoom), zoom => ({ zoom }))
  if (c.torch && (want?.torch || applied.torch)) add('torch', !!want.torch, torch => ({ torch }))
  if (c.whiteBalanceMode?.includes('manual') && (want?.whiteBalanceLocked || applied.wb))
    add('wb', !!want.whiteBalanceLocked, on => ({ whiteBalanceMode: on ? 'manual' : 'continuous' }))
  for (const x of a) await track.applyConstraints({ advanced: [x] }).catch(() => {})
}
const fit = (v, r) => Math.min(r.max, Math.max(r.min, v))
/** Zoom has its own path past the queue. While one step is on its way, only the newest target is kept. */
let zoomBusy = false,
  zoomNext = null
async function zoomTo(v, here) {
  zoomNext = v
  draw()
  if (zoomBusy) return
  zoomBusy = true
  try {
    while (zoomNext != null && track) {
      const r = caps().zoom,
        z = r && fit(zoomNext, r),
        on = track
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
function report(chosenHere = false) {
  const s = track?.getSettings?.() || {},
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
function set(s, d) {
  status = s
  detail = d
  report()
}
const EFFECT = [0.5, 1, 2, 3, 5],
  label = v => (v < 1 ? String(v).replace('0.', '.') : +v.toFixed(1) + '×')
/** Draws the live controls from what the camera really offers. */
function draw() {
  const c = caps(),
    s = track?.getSettings?.() || {},
    l = lensNow(),
    f = l?.factor || 1
  const z = c.zoom,
    now = +((zoomNext ?? s.zoom ?? 1) * f).toFixed(2),
    steps = z ? EFFECT.filter(v => v >= z.min * f - 0.01 && v <= z.max * f) : []
  const at = steps.filter(v => v <= now + 0.01).at(-1) ?? steps[0]
  $('zooms').hidden = steps.length < 2
  // Buttons stay in place while their text changes. A new one under the finger would lose the tap.
  keep($('zooms'), steps.join(), () =>
    steps.map(v =>
      radio(false, () => zoomHere(v / (lensNow()?.factor || 1)), document.createElement('span'), v + ' times'),
    ),
  )
  steps.forEach((v, i) => {
    const b = $('zooms').children[i]
    b.setAttribute('aria-checked', String(v === at))
    b.firstChild.textContent = v === at ? label(now) : label(v).replace('×', '')
  })
  $('torch').hidden = !c.torch
  $('torch').setAttribute('aria-pressed', String(!!want?.torch))
  $('lens').hidden = lenses.length < 2
  $('flip').hidden = !(lenses.some(l => l.front) && lenses.some(l => !l.front))
  const group = (name, list) => {
    if (!list.length) return []
    const h = document.createElement('h2'),
      g = document.createElement('div')
    h.textContent = name
    g.className = 'tiles'
    g.setAttribute('role', 'radiogroup')
    g.setAttribute('aria-label', name)
    g.append(
      ...list.map(x => {
        const b = document.createElement('b'),
          n = document.createElement('small')
        b.textContent = x.kind === 'auto' ? 'Auto' : x.factor ? x.factor + '×' : x.label
        if (x.kind !== 'auto' && !x.factor) b.className = 'name'
        n.textContent = x.kind === 'auto' ? 'All lenses' : x.factor ? x.label : 'Fixed lens'
        const r = radio(false, () => pickLens(x.id), [b, n])
        r.dataset.id = x.id
        return r
      }),
    )
    return [h, g]
  }
  keep($('lenses'), JSON.stringify(lenses), () => [
    ...group(
      'Back camera',
      lenses.filter(l => !l.front),
    ),
    ...group(
      'Front camera',
      lenses.filter(l => l.front),
    ),
  ])
  for (const b of $('lenses').querySelectorAll('button'))
    b.setAttribute('aria-checked', String(b.dataset.id === (picking ?? l?.id)))
}
/** Rebuilds the content only when `key` says that it is different. */
function keep(box, key, make) {
  if (box.dataset.key !== key) {
    box.dataset.key = key
    box.replaceChildren(...make())
  }
}
function radio(on, act, inside, name) {
  const b = document.createElement('button')
  b.setAttribute('role', 'radio')
  b.setAttribute('aria-checked', String(on))
  if (name) b.setAttribute('aria-label', name)
  b.append(...[inside].flat())
  b.onclick = act
  return b
}
let picking = null,
  lastBack
const zoomHere = zoom => {
  want = { ...want, zoom }
  zoomTo(zoom, true)
}
async function pickLens(id) {
  sheet(false)
  if (id === lensNow()?.id) return
  if (!lensNow()?.front) lastBack = lensNow()?.id
  picking = id
  document.body.dataset.busy = ''
  draw()
  try {
    await change({ ...want, lens: id, zoom: null, torch: false }, true)
  } finally {
    picking = null
    delete document.body.dataset.busy
    draw()
  }
}
let opener
const whole = () => $('sheet').classList.toggle('whole', $('sheet').scrollHeight <= $('sheet').clientHeight)
addEventListener('resize', whole)
function sheet(open) {
  letGo()
  document.body.classList.toggle('sheet', open)
  whole()
  $('sheet').inert = !open
  if (open) {
    opener = document.activeElement
    $('close').focus({ preventScroll: true })
  } else opener?.focus?.({ preventScroll: true })
}
$('lens').onclick = () => {
  draw()
  sheet(true)
}
$('close').onclick = $('shade').onclick = () => sheet(false)
addEventListener('keydown', e => {
  if (e.key === 'Escape') sheet(false)
})
/* Swipe the sheet down to close it. It follows the finger, then the stylesheet's transition takes over from there. */
let swipe
const letGo = () => {
  swipe = null
  for (const n of [$('sheet'), $('shade')]) {
    n.classList.remove('held')
    n.style.transform = n.style.opacity = ''
  }
}
$('sheet').onpointerdown = e => {
  if (!e.isPrimary || !(e.target.closest('.grab') || $('sheet').classList.contains('whole'))) return
  swipe = {
    id: e.pointerId,
    y: e.clientY,
    from: 0,
    at: 0,
    last: e.clientY,
    time: e.timeStamp,
    speed: 0,
    moved: false,
  }
}
$('sheet').onpointermove = e => {
  const s = swipe
  if (!s || e.pointerId !== s.id) return
  const by = e.clientY - s.y
  if (!s.moved) {
    if (Math.abs(by) < 6) return
    s.moved = true
    // It may still be opening, so it goes on from where it is now.
    s.from = new DOMMatrix(getComputedStyle($('sheet')).transform).m42 - by
    $('sheet').setPointerCapture(s.id)
    for (const n of [$('sheet'), $('shade')]) n.classList.add('held')
  }
  if (e.clientY !== s.last) {
    s.speed = (e.clientY - s.last) / Math.max(e.timeStamp - s.time, 8)
    s.last = e.clientY
    s.time = e.timeStamp
  }
  const to = s.from + by
  s.at = to < 0 ? to * 0.12 : to // resists upwards
  $('sheet').style.transform = `translateY(${s.at}px)`
  $('shade').style.opacity = String(1 - Math.max(0, s.at) / $('sheet').offsetHeight)
}
let swiped = 0
$('sheet').onpointerup = e => {
  const s = swipe
  if (!s || e.pointerId !== s.id) return
  if (!s.moved) {
    swipe = null
    return
  }
  swiped = e.timeStamp
  const speed = e.timeStamp - s.time > 50 ? 0 : s.speed // px per ms; a resting finger has none
  if (speed > 0.4 || (speed > -0.1 && s.at > $('sheet').offsetHeight * 0.4)) sheet(false)
  else letGo()
}
$('sheet').onpointercancel = e => {
  if (e.pointerId === swipe?.id) letGo()
}
// A swipe that began on a lens must not choose it.
$('sheet').addEventListener(
  'click',
  e => {
    if (e.timeStamp - swiped < 60) {
      e.stopPropagation()
      e.preventDefault()
    }
  },
  true,
)
$('flip').onclick = () => {
  const front = lensNow()?.front,
    back = lenses.filter(l => !l.front)
  pickLens((front ? back.find(l => l.id === lastBack) || back[0] : lenses.find(l => l.front)).id)
}
$('torch').onclick = () => {
  want = { ...want, torch: !want.torch }
  draw()
  applyControls().then(() => report(true))
}

/* Pinch to zoom, like the Camera app */
const fingers = new Map()
let pinch
const spread = () => {
  const [a, b] = [...fingers.values()]
  return Math.hypot(a.x - b.x, a.y - b.y)
}
$('video').onpointerdown = e => {
  $('video').setPointerCapture(e.pointerId)
  fingers.set(e.pointerId, { x: e.clientX, y: e.clientY })
  const z = caps().zoom
  pinch = fingers.size === 2 && z ? { from: spread(), zoom: want.zoom ?? track.getSettings().zoom ?? 1, z } : null
}
$('video').onpointermove = e => {
  if (!fingers.has(e.pointerId)) return
  fingers.set(e.pointerId, { x: e.clientX, y: e.clientY })
  if (pinch) zoomHere(+fit((pinch.zoom * spread()) / pinch.from, pinch.z).toFixed(2))
}
$('video').onpointerup = $('video').onpointercancel = e => {
  fingers.delete(e.pointerId)
  pinch = null
}

const denied = e => e.name === 'NotAllowedError'
function cameraError(e) {
  if (denied(e)) {
    set('denied')
    card(
      'The camera is blocked',
      standalone
        ? 'Close the app and open it again, then choose Allow. If it does not ask, check Settings, Apps, Safari, Camera.'
        : 'Open the page menu in the address bar, choose Website Settings and set Camera to Allow. Then try again.',
      'Try again',
      begin,
    )
  } else {
    set('failed', e.name)
    card("The camera didn't start", 'Close other apps that use the camera, then try again.', 'Try again', begin)
  }
}
/** Applies a request from the PC or from this page. Requests run one after another; only the newest waiting one counts. */
let busy = false,
  later
const differs = (a, b, keys) => keys.some(k => a?.[k] !== b[k])
async function change(next, here) {
  if (busy) {
    later = [next, here]
    return
  }
  const old = want
  want = next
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
      await pc?.getSenders()[0]?.replaceTrack(track)
    } else {
      await applyControls()
      draw()
    }
    if (reopen || differs(old, next, ['mode', 'maxKbps'])) await tune()
    status = 'live'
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

/* Connection */
const say = m => {
  if (ws?.readyState === 1) ws.send(JSON.stringify(m))
}
async function tune() {
  const s = pc?.getSenders()[0]
  if (!s) return
  const p = s.getParameters()
  if (!p.encodings?.length) return
  p.encodings[0].maxBitrate = want.maxKbps * 1000
  p.encodings[0].maxFramerate = want.fps
  // Call and Remote keep motion smooth on a slow link. Studio keeps every pixel.
  p.degradationPreference = want.mode === 'studio' ? 'maintain-resolution' : 'maintain-framerate'
  await s.setParameters(p).catch(() => {})
}
async function call() {
  const me = ++media
  pc?.close()
  const c = (pc = new RTCPeerConnection())
  const x = c.addTransceiver(track, {
    direction: 'sendonly',
    streams: [stream],
    sendEncodings: [{ maxBitrate: want.maxKbps * 1000, maxFramerate: want.fps }],
  })
  const all = RTCRtpSender.getCapabilities('video').codecs,
    h264 = all
      .filter(k => /h264/i.test(k.mimeType))
      .sort((a, b) => /=640/.test(b.sdpFmtpLine) - /=640/.test(a.sdpFmtpLine))
  x.setCodecPreferences?.([...h264, ...all.filter(k => /rtx/i.test(k.mimeType))])
  c.onconnectionstatechange = () => {
    if (me === media && c.connectionState === 'failed') retryMedia()
  }
  await tune()
  await c.setLocalDescription()
  await Promise.race([
    new Promise(r => {
      const f = () => c.iceGatheringState === 'complete' && r()
      c.onicegatheringstatechange = f
      f()
    }),
    wait(1500),
  ])
  if (me === media) say({ t: 'offer', sdp: c.localDescription.sdp })
}
let mediaT
const retryMedia = () => {
  clearTimeout(mediaT)
  mediaT = setTimeout(() => {
    if (running && ws?.readyState === 1 && document.visibilityState === 'visible') call()
  }, 1000)
}
// Without a starting value the bitrate begins near 0.3 Mbit/s and needs many seconds to climb.
const boost = sdp => sdp.replace(/(a=fmtp:\d+ (?!apt=)[^\r\n]*)/g, `$1;x-google-start-bitrate=${want.startKbps}`)
function connect() {
  clearTimeout(mediaT)
  const w = (ws = new WebSocket(`wss://${location.host}/api/v1/session`))
  const giveUp = setTimeout(() => w.close(), 8000)
  w.onopen = () => say({ t: 'hello', protocol: PROTOCOL, client: { kind: 'web', version: '1' } })
  w.onmessage = async e => {
    if (w !== ws) return
    const m = JSON.parse(e.data)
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
        .setRemoteDescription({ type: 'answer', sdp: boost(m.sdp) })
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
    setTimeout(
      () => {
        if (running && w === ws && document.visibilityState === 'visible') connect()
      },
      Math.min(5000, 400 * 2 ** tries++),
    )
  }
}
let hintT
function goLive() {
  document.body.dataset.view = 'live'
  $('way').hidden = true
  draw()
  $('hint').classList.remove('gone')
  clearTimeout(hintT)
  hintT = setTimeout(() => $('hint').classList.add('gone'), 6000)
}
async function awake() {
  try {
    if (!lock || lock.released) lock = await navigator.wakeLock.request('screen')
  } catch {}
}
function release() {
  media++
  const w = ws
  ws = null
  w?.close()
  pc?.close()
  pc = null
  stream?.getTracks().forEach(t => {
    t.onended = null
    t.stop()
  })
  track = stream = null
  lock?.release?.().catch(() => {})
  lock = null
}

async function begin() {
  $('go').disabled = true
  running = true
  status = 'starting'
  detail = undefined
  try {
    await openCamera()
    status = 'live'
  } catch (e) {
    // Tell the PC why there is no picture before stopping here.
    status = denied(e) ? 'denied' : 'failed'
    detail = e.name
    cameraError(e)
  }
  awake()
  connectOnce()
}
const connectOnce = () => {
  if (!ws || ws.readyState > 1) connect()
  else if (status === 'live') {
    report()
    call().then(goLive)
  }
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
    status = 'live'
  } catch (e) {
    return cameraError(e)
  }
  if (!ws || ws.readyState > 1) {
    tries = 0
    connect()
  } else {
    report()
    if (!['connected', 'connecting', 'new'].includes(pc?.connectionState)) call()
    else await pc.getSenders()[0]?.replaceTrack(track)
  }
})
addEventListener('pagehide', () => {
  if (running) set('paused')
})

const token = location.pathname.match(/^\/pair\/([0-9a-f]+)$/)?.[1]
if (token)
  pair(token).catch(() =>
    ended("Can't reach your PC", 'Check that the phone is on the same network, then scan the code again.'),
  )
else if (home === 'claim')
  claim().catch(() => ended("Can't reach your PC", 'Check that the phone is on the same network.', 'Try again'))
else if (home === 'known' && !standalone) guide()
else ready()
