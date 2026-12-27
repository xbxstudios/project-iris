// Takes the pictures in docs/images again: `pnpm pictures`, or only some of them: `pnpm pictures scenes webcam`.
// Everything in them is made up: the interface runs in a browser with the simulated phone from apps/desktop/src/fake.ts, and
// the camera sees pictures/scene.svg. Needs a Chromium, named in EDGE unless it is Edge on Windows.
import { spawn } from 'node:child_process'
import { mkdirSync, readFileSync, writeFileSync } from 'node:fs'
import http from 'node:http'
import { fileURLToPath } from 'node:url'
import { browser } from '../checks/cdp.mjs'

const root = fileURLToPath(new URL('../', import.meta.url)),
  file = (f, how = 'utf8') => readFileSync(root + f, how),
  APP = 'http://localhost:5173/',
  /** A screen with little on it gets the smaller window, so that it stays readable. */
  LARGE = [1180, 760],
  SMALL = [940, 600],
  PHONE = [393, 798]
const scene = 'data:image/svg+xml;base64,' + file('scripts/pictures/scene.svg', 'base64'),
  qr = file('scripts/pictures/qr.svg')

/* The app's window */

/** Runs in the page: plays the native video under the interface, with the app's own crop, colors and backdrop. */
async function video(scene) {
  const { region, toned } = await import('/src/look.ts'),
    image = new Image()
  image.src = scene
  await image.decode()
  const canvas = (width, height) => {
    const c = Object.assign(document.createElement('canvas'), { width, height })
    return [c, c.getContext('2d', { willReadFrequently: true })]
  }
  /** What the lens sees, before crop and colors. */
  const camera = (w, h) => {
    const [, g] = canvas(w, h),
      c = fake.state().camera,
      factor = c?.lenses.find(l => l.id === c.lens)?.factor ?? 1,
      k = Math.max(1, factor * (c?.zoom ?? 1))
    // The face stays in view when the lens comes closer.
    g.drawImage(image, (w * (1 - k)) / 2, h * 0.42 * (1 - k), w * k, h * k)
    return { width: w, height: h, rgba: g.getImageData(0, 0, w, h).data }
  }
  fake.thumb(() => camera(240, 135))

  const layer = document.createElement('div')
  layer.style.cssText = 'position:fixed;inset:0;z-index:-1'
  document.body.prepend(layer)

  const finished = (l, w = 1920, h = 1080) => {
    const r = region(l, w / h),
      [whole, a] = canvas(w, h),
      [part, b] = canvas(Math.round(r.w * w), Math.round(r.h * h))
    a.putImageData(toned(camera(w, h), l), 0, 0)
    b.drawImage(whole, -r.x * w, -r.y * h)
    return part
  }
  window.small = look => finished(look, 240, 135).toDataURL('image/jpeg', 0.8)
  /** Same math as `glow` in crates/iris-media/src/linux/shader.wgsl. */
  const glow = picture => {
    const w = 64,
      h = 36,
      [small, a] = canvas(w, h),
      [out, b] = canvas(w, h)
    a.imageSmoothingQuality = 'high'
    a.drawImage(picture, 0, 0, w, h)
    const from = a.getImageData(0, 0, small.width, small.height).data,
      to = b.createImageData(w, h)
    for (let y = 0; y < h; y++)
      for (let x = 0; x < w; x++) {
        const c = [0, 0, 0]
        let all = 0
        for (let i = -6; i <= 6; i++)
          for (let j = -6; j <= 6; j++) {
            const k = Math.exp(-(i * i + j * j) / 14),
              u = Math.min(w - 1, Math.max(0, Math.round(x + i * 0.045 * w))),
              v = Math.min(h - 1, Math.max(0, Math.round(y + j * 0.045 * h)))
            all += k
            for (let n = 0; n < 3; n++) c[n] += (k * from[(v * w + u) * 4 + n]) / 255
          }
        const [red, green, blue] = c.map(n => n / all),
          bright = red * 0.2126 + green * 0.7152 + blue * 0.0722
        to.data.set([...[red, green, blue].map(n => ((n * 0.3) / (bright + 0.45)) * 255), 255], (y * w + x) * 4)
      }
    b.putImageData(to, 0, 0)
    return out
  }
  const put = (c, x, y, w, h) => {
    c.style.cssText = `position:absolute;left:${x}px;top:${y}px;width:${w}px;height:${h}px;border-radius:10px`
    layer.append(c)
  }
  window.paint = async () => {
    layer.replaceChildren()
    const picture = finished(fake.look())
    fake.set({ picture: [picture.width, picture.height] })
    await new Promise(r => setTimeout(r, 150))
    const p = fake.calls.findLast(c => c.do === 'place'),
      [left, top, right, bottom] = p.stage.map(v => v / devicePixelRatio),
      k = 1 / devicePixelRatio
    put(glow(picture), left, top, right - left, bottom - top)
    put(picture, p.x * k, p.y * k, p.w * k, p.h * k)
  }
}

/* The phone's page */

/** Runs before the page's own script: a camera that sees the scene, and a PC that answers. */
function simulated(scene) {
  const canvas = Object.assign(document.createElement('canvas'), { width: 1080, height: 1920 }),
    g = canvas.getContext('2d'),
    image = new Image()
  image.src = scene
  setInterval(() => image.complete && g.drawImage(image, -1167, 0, 3413, 1920), 100)
  const lens = (label, facing, min) => ({
    kind: 'videoinput',
    deviceId: label,
    label,
    min,
    getCapabilities: () => ({ facingMode: [facing] }),
  })
  const lenses = [
    lens('Front Camera', 'user', 1),
    lens('Back Triple Camera', 'environment', 0.5),
    lens('Back Ultra Wide Camera', 'environment', 1),
    lens('Back Camera', 'environment', 1),
    lens('Back Telephoto Camera', 'environment', 1),
  ]
  const open = async ({ video: v }) => {
    const l = lenses.find(x => x.deviceId === v.deviceId?.exact) ?? lenses[1],
      stream = canvas.captureStream(30),
      [track] = stream.getVideoTracks(),
      now = { deviceId: l.deviceId, zoom: 1, torch: false, width: 1080, height: 1920, frameRate: 30 }
    track.getSettings = () => ({ ...now })
    track.getCapabilities = () => ({ zoom: { min: l.min, max: 10 }, torch: true, whiteBalanceMode: ['manual'] })
    track.applyConstraints = async c => void Object.assign(now, c.advanced[0])
    return stream
  }
  const own = (of, name, value) => Object.defineProperty(of, name, { value })
  own(navigator, 'mediaDevices', { enumerateDevices: async () => lenses, getUserMedia: open })
  own(navigator, 'permissions', { query: async () => ({ state: 'prompt' }) })
  own(navigator, 'standalone', false)
  RTCRtpSender.getCapabilities = () => ({
    codecs: [{ mimeType: 'video/H264', clockRate: 90000, sdpFmtpLine: 'packetization-mode=1;profile-level-id=42e01f' }],
  })
  const want = { mode: 'call', width: 1920, height: 1080, fps: 30, lens: null, zoom: null, torch: false }
  window.WebSocket = class {
    readyState = 1
    constructor() {
      setTimeout(() => {
        this.onopen()
        this.onmessage({
          data: JSON.stringify({
            t: 'welcome',
            want: { ...want, whiteBalanceLocked: false, startKbps: 6000, maxKbps: 12000 },
          }),
        })
      }, 50)
    }
    send() {}
    close() {}
  }
}
const page = (name, script) =>
  file(`apps/phone/${name}.html`)
    .replace('/*{{CSS}}*/', () => file('apps/phone/phone.css'))
    .replace('/*{{JS}}*/', () => script)
    .replaceAll('{{APP}}', 'Iris')
    .replaceAll('{{NONCE}}', 'x')
    .replaceAll('{{NAME}}', 'Iris Local CA 1A2B3C')
    .replaceAll('{{HTTPS}}', '192.168.1.20:8443')
const IPHONE =
  'Mozilla/5.0 (iPhone; CPU iPhone OS 18_7 like Mac OS X) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/27.0 Mobile/15E148 Safari/604.1'

/* What to take */

const press = text =>
    `[...document.querySelectorAll('button')].find(b=>b.innerText.trim().startsWith(${JSON.stringify(text)})).click()`,
  tab = t => `document.querySelector('.rail [data-t=${t}]').click()`,
  settings = t => [tab('Settings'), press(t)],
  live = (prefs = {}) => ({ s: 'live', prefs: { welcomed: true, open: true, tab: 'Camera', ...prefs } }),
  start = { path: '/start/ab12#cd34' },
  steps = { ...start, do: ["$('go').onclick=()=>settings()", "$('go').click()"] }
const LOOK = { brightness: 0, contrast: 0, saturation: 0, temperature: 0, aspect: null, zoom: 1, x: 0, y: 0, turns: 0 }
const AUTO = { id: 'Auto', label: 'Auto', front: false, kind: 'auto', factor: 1 },
  asScene = (id, name, look) => ({ id, name, look: { ...LOOK, mirror: false, ...look }, lens: AUTO, zoom: 1 })
const SCENES = [
  asScene('a', 'Desk'),
  asScene('b', 'Face', { zoom: 1.5, y: -0.6, brightness: 6, contrast: 8, saturation: -4, temperature: 10 }),
  asScene('c', 'Story', { aspect: 9 / 16, brightness: 2, contrast: 22, saturation: 18 }),
]

/** Each picture is a window, phones, or a window with a phone in front. */
const PICTURES = {
  iris: { app: live() },
  'first-start': { app: { s: 'firstRun', small: true } },
  'scan-at-home': { app: { s: 'setScan', small: true }, phones: [start] },
  tailscale: { app: { s: 'setPhone', small: true } },
  allow: { app: { s: 'setNumber', small: true }, phones: [{ path: '/pair/ab12#guided' }] },
  phone: {
    phones: [
      steps,
      { path: '/', allowed: true },
      { path: '/', do: ["document.querySelector('#go').click()"], live: true },
    ],
  },
  webcam: { app: live({ tab: 'Webcam' }) },
  scenes: { app: live({ tab: 'Scenes', scenes: SCENES, scene: 'b' }) },
  recording: { app: { ...live({ open: false }), query: '&rec=on' } },
  obs: { app: { ...live({ open: false }), small: true, do: [...settings('General'), press('OBS feed')] } },
  shortcuts: { app: { ...live({ open: false }), small: true, do: settings('Shortcuts') } },
  closing: { app: { ...live({ open: false }), small: true, query: '&closing' } },
  firewall: { app: { s: 'waiting', prefs: { welcomed: true, open: false }, query: '&blocked', small: true } },
}

/* Taking them */

async function takeWindow(b, x) {
  await b.send('Emulation.setUserAgentOverride', { userAgent: '' })
  await b.size(...(x.small ? SMALL : LARGE), 2)
  await b.send('Page.navigate', { url: APP })
  await b.until('window.fake')
  const play = () => b.ev(`(${video})(${JSON.stringify(scene)})`),
    prefs = x.prefs && { ...x.prefs }
  if (prefs?.scenes) {
    await play()
    prefs.scenes = await b.ev(`(${JSON.stringify(prefs.scenes)}).map(x=>({...x,picture:small(x.look)}))`)
    prefs.look = prefs.scenes.find(y => y.id === prefs.scene).look
  }
  await b.ev(`localStorage.clear();${prefs ? `localStorage.prefs=${JSON.stringify(JSON.stringify(prefs))}` : ''}`)
  await b.send('Page.navigate', { url: `${APP}?s=${x.s}${x.query ?? ''}` })
  await b.until("window.fake&&document.querySelector('.win')")
  // The simulated codes are only a few squares.
  await b.ev(
    `(q=>{const s=fake.state();fake.set({code:s.code&&{...s.code,qr:q},steps:s.steps&&{...s.steps,qr:q}})})(${JSON.stringify(qr)})`,
  )
  // Black, as the app's window is behind the interface.
  await b.ev("document.documentElement.style.background='#000'")
  if (x.s === 'live') await play()
  for (const d of x.do ?? []) {
    await b.ev(d + ';0')
    await b.sleep(400)
  }
  if (x.s === 'live') await b.ev('paint()')
  await b.sleep(x.s === 'live' ? 500 : 2600)
  return picture(b)
}
async function takePhone(b, x, server) {
  await b.send('Emulation.setUserAgentOverride', { userAgent: IPHONE })
  await b.size(...PHONE, 2)
  server.allowed = x.allowed
  await b.send('Page.navigate', { url: 'about:blank' })
  await b.send('Page.navigate', { url: server.url + x.path })
  await b.until("document.querySelector('#card')")
  await b.sleep(700)
  for (const d of x.do ?? []) await b.ev(d + ';0')
  if (x.live) await b.until("document.body.dataset.view==='live'")
  await b.sleep(1200)
  return picture(b)
}
const picture = async b => 'data:image/png;base64,' + (await b.send('Page.captureScreenshot', { format: 'png' })).data

/** Rounded corners, a thin edge for dark pages, and the phone's body. The rest stays see-through. */
async function together(b, app, [wide, high], phones, to) {
  const phone = src =>
    `<figure><div><time>9:41</time><i></i><svg viewBox="0 0 25 12"><rect x=".5" y=".5" width="21" height="11" rx="3.5" fill="none" stroke="#fff" stroke-opacity=".45"/><rect x="2" y="2" width="18" height="8" rx="2" fill="#fff"/><path d="M23 4v4c1-.3 1.500-1.100 1.500-2S24 4.300 23 4z" fill="#fff" fill-opacity=".5"/></svg></div><img src="${src}"></figure>`
  const w = app ? wide + (phones.length ? 90 : 0) : phones.length * 417 + (phones.length - 1) * 48,
    h = app ? high + (phones.length ? 40 : 0) : 876
  await b.size(w, h, app ? 2 : 1.5)
  await b.send('Page.navigate', { url: 'about:blank' })
  await b.send('Emulation.setDefaultBackgroundColorOverride', { color: { r: 0, g: 0, b: 0, a: 0 } })
  await b.ev(
    `document.documentElement.innerHTML=${JSON.stringify(`<style>
      body{margin:0;display:flex;gap:48px;font:600 16px/1 Inter,system-ui,sans-serif;color:#fff}
      .app{width:${wide}px;height:${high}px;border-radius:12px}
      .app+u{position:absolute;inset:0 auto auto 0;width:${wide - 2}px;height:${high - 2}px;border:1px solid #ffffff24;border-radius:12px}
      figure{margin:0;width:393px;padding:12px;border-radius:62px;background:#17171a;box-shadow:inset 0 0 0 1.5px #ffffff38,inset 0 0 0 5px #050506}
      figure>*{display:block;width:393px;background:#000}
      figure>div{position:relative;height:54px;border-radius:50px 50px 0 0;margin-bottom:-1px}
      time{position:absolute;left:52px;top:21px}
      figure i{position:absolute;left:134px;top:12px;width:125px;height:36px;border-radius:18px;background:#17171a}
      figure svg{position:absolute;right:46px;top:23px;width:27px}
      figure img{height:798px;border-radius:0 0 50px 50px}
      .app~figure{position:absolute;right:0;bottom:0;zoom:.68;box-shadow:inset 0 0 0 1.5px #ffffff38,inset 0 0 0 5px #050506}
    </style>${app ? `<img class="app" src="${app}"><u></u>` : ''}${phones.map(phone).join('')}`)};0`,
  )
  await b.ev('Promise.all([...document.images].map(i=>i.decode())).then(()=>0)')
  const { data } = await b.send('Page.captureScreenshot', { format: 'webp', quality: 86 })
  await b.send('Emulation.setDefaultBackgroundColorOverride')
  mkdirSync(root + 'docs/images', { recursive: true })
  writeFileSync(to, Buffer.from(data, 'base64'))
  console.log(to.slice(root.length), Math.round((data.length * 0.75) / 1024) + ' KB')
}

const names = process.argv.slice(2)
for (const n of names)
  if (!PICTURES[n]) throw Error(`No picture is called ${n}. There are ${Object.keys(PICTURES).join(', ')}.`)

// Uses `pnpm dev` if it runs already.
const up = () =>
  fetch(APP).then(
    () => true,
    () => false,
  )
let dev
if (!(await up())) {
  dev = spawn('pnpm', ['dev'], {
    cwd: root,
    stdio: 'ignore',
    shell: process.platform === 'win32',
    detached: process.platform !== 'win32',
  })
  for (let i = 0; i < 300 && !(await up()); i++) await new Promise(r => setTimeout(r, 100))
}
const server = { allowed: false },
  web = http
    .createServer((q, r) => {
      if (q.url === '/api/v1/pair') {
        if (q.method === 'POST') return r.end('{"digits":"4821"}')
        return server.allowed ? r.end('{"state":"approved"}') : undefined
      }
      r.setHeader('content-type', 'text/html')
      if (q.url.startsWith('/start/'))
        return r.end(page('setup', 'window.fetch=async()=>{throw 0};' + file('apps/phone/setup.js')))
      r.end(
        page('index', `(${simulated})(${JSON.stringify(scene)});` + file('apps/phone/dist/phone.js')).replace(
          '{{HOME}}',
          '',
        ),
      )
    })
    .listen(0)
server.url = 'http://localhost:' + web.address().port

const b = await browser(...LARGE)
await b.send('Emulation.setScrollbarsHidden', { hidden: true })
try {
  for (const [name, x] of Object.entries(PICTURES)) {
    if (names.length && !names.includes(name)) continue
    const app = x.app && (await takeWindow(b, x.app)),
      phones = []
    for (const p of x.phones ?? []) phones.push(await takePhone(b, p, server))
    await together(b, app, x.app?.small ? SMALL : LARGE, phones, `${root}docs/images/${name}.webp`)
  }
  if (b.errors.length) console.error(b.errors.join('\n'))
} finally {
  b.close()
  web.close()
  web.closeAllConnections()
  if (dev) process.platform === 'win32' ? spawn('taskkill', ['/pid', dev.pid, '/T', '/F']) : process.kill(-dev.pid)
}
