// Development only: lets the interface run in a normal browser, in any state. Try ?s=approval.
import type { Api, Lens, LensKind, Look, Phase, Recording, State, Thumb, WebcamStatus } from './api'
const q = new URLSearchParams(location.search)
const qr =
  '<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 8 8"><path d="M0 0h3v3H0zM5 0h3v3H5zM0 5h3v3H0zM4 4h1v1H4zM6 5h2v1H6zM5 7h2v1H5z"/></svg>'
const lens = (id: string, kind: LensKind, factor: number | null): Lens => ({
  id,
  label: id,
  front: kind === 'front',
  kind,
  factor,
})
const base: State = {
  app: 'Iris',
  linux: q.has('linux'),
  phase: 'live',
  problem: null,
  again: false,
  code: null,
  steps: null,
  approval: null,
  connected: 'a',
  devices: [{ id: 'a', name: 'iPhone', added: 1766700000, lastSeen: 1766700000 }],
  camera: {
    status: 'live',
    detail: null,
    lenses: [
      lens('Auto', 'auto', 1),
      lens('Ultra wide', 'ultraWide', 0.5),
      lens('Main', 'wide', 1),
      lens('Telephoto', 'telephoto', 3),
      lens('Front', 'front', 1),
    ],
    lens: 'Auto',
    zoomRange: { min: 0.5, max: 10, step: 0.1 },
    zoom: 1,
    torchAvailable: true,
    torch: false,
    whiteBalanceLock: true,
    whiteBalanceLocked: false,
    width: 1920,
    height: 1080,
    fps: 30,
    chosenHere: false,
  },
  want: {
    mode: 'call',
    width: 1920,
    height: 1080,
    fps: 30,
    lens: 'Auto',
    zoom: 1,
    torch: false,
    whiteBalanceLocked: false,
    startKbps: 6000,
    maxKbps: 12000,
  },
  stats: { width: 1920, height: 1080, fps: 30, kbps: 4200, receiveMs: 3, rttMs: 9, lossPercent: 0, path: 'local' },
  picture: [1920, 1080],
  useTailscale: true,
  useLocal: true,
  prefer: 'local',
  tailscale: { state: 'ready', name: 'my-pc.example.ts.net', ip: '100.64.0.20', phone: false },
  lan: '192.168.1.20',
  canCloseCode: false,
  webcam: {
    status: (q.get('webcam') as WebcamStatus) ?? 'ready',
    inUse: q.has('used'),
    problem: null,
    name: 'Iris',
  },
  firewallBlocks: q.has('blocked'),
  startsWithWindows: false,
  tray: !q.has('trayless'),
  keepsRunning: true,
  askClose: q.has('closing'),
  version: '0.1.0',
  update: { is: 'idle' },
  updatesItself: true,
  capture: {
    recording: (q.get('rec') ?? 'off') as Recording,
    seconds: 754,
    folder: 'C:\\Users\\you\\Videos\\Iris',
    room: q.has('low') ? 240 : 52000,
    low: q.has('low'),
    choice: { quality: 'standard', largest: 'full', snapshots: 'png' },
    size: [1920, 1080],
    minute: { small: 46656000, standard: 93312000, high: 186624000 },
    saved: null,
    count: 0,
  },
  feed: null,
  feedWatched: false,
}
const code: State['code'] = {
  url: 'https://192.168.1.20:8443/pair/0123456789abcdef0123456789abcdef',
  qr,
  via: 'local',
  expires: 0,
}
const off = { camera: null, stats: null, connected: null, picture: null }
const noHttps = (phone: boolean): State['tailscale'] => ({ state: 'noHttps', name: 'my-pc.example.ts.net', phone })
const cert: State['steps'] = {
  url: 'http://192.168.1.20:8480/start/0123456789abcdef0123456789abcdef#0123456789abcdef0123456789abcdef',
  qr,
  byHand: qr,
  name: 'Iris Local CA 1A2B3C',
  opened: false,
}
/** Nobody was here before, so the interface shows the onboarding. */
const first: Partial<State> = { ...off, devices: [], useTailscale: false, useLocal: false, prefer: null }
const away: Partial<State> = { ...first, useTailscale: true, prefer: 'tailscale' },
  home: Partial<State> = { ...first, useLocal: true, prefer: 'local' }
const variants: Record<string, Partial<State>> = {
  reconnecting: { camera: null, stats: null },
  stalled: { stats: { ...base.stats!, fps: 0, kbps: 0 } },
  firstRun: { ...first, tailscale: { state: 'notInstalled' }, webcam: { ...base.webcam, status: 'missing' } },
  setTailscale: { ...away, tailscale: { state: 'notInstalled' } },
  setPhone: { ...away, tailscale: noHttps(false) },
  setHttps: { ...away, tailscale: noHttps(true) },
  setScan: { ...home, steps: cert },
  setTrust: { ...home, steps: { ...cert, opened: true } },
  setNumber: { ...home, approval: { id: 'x', name: 'iPhone', digits: '4821' } },
  setCamera: { ...home, connected: 'a' },
  waiting: { ...off, code },
  waitingTailscale: { ...off, prefer: 'tailscale', tailscale: noHttps(false) },
  steps: { ...off, steps: cert },
  approval: { ...off, approval: { id: 'x', name: 'iPhone', digits: '4821' } },
  connecting: off,
  weak: { stats: { ...base.stats!, fps: 14, kbps: 900, lossPercent: 9, rttMs: 210 } },
  error: {
    ...off,
    problem:
      'Iris can’t open its phone connection: port 8443 on 192.168.1.20 is not available. Another program may be using it.',
  },
}
// ?long shows the longest values that can really happen: other languages, long names, a full disk, an error from Windows.
const back = [
  'Rückseitige Triple-Kamera',
  'Rückseitige Dual-Weitwinkelkamera',
  'Rückseitige Ultra-Weitwinkelkamera',
  'Rückkamera',
  'Rückseitige Telekamera',
].map(x => lens(x, 'other', null))
const long: Partial<State> = {
  devices: [
    { id: 'a', name: 'Aleksandra Wiśniewska-Kowalczyks iPhone', added: 1, lastSeen: 1766700000 },
    { id: 'b', name: 'J', added: 1, lastSeen: 1766700000 },
    { id: 'c', name: 'Bartholomews-Zweittelefon-Wohnzimmer-Cam', added: 1, lastSeen: 1700000000 },
  ],
  camera: {
    ...base.camera!,
    lenses: [...back, lens('Frontkamera', 'front', 1)],
    lens: back[0].id,
    zoomRange: { min: 1, max: 123.8, step: 0.1 },
  },
  want: { ...base.want, mode: 'studio', width: 3840, height: 2160, fps: 60, lens: back[0].id },
  stats: {
    width: 3840,
    height: 2160,
    fps: 60,
    kbps: 123400,
    receiveMs: 128,
    rttMs: 1284,
    lossPercent: 12.5,
    path: 'tailscale',
  },
  lan: 'fd7a:115c:a1e0:ab12:4843:cd96:6258:b240',
  tailscale: {
    state: 'ready',
    name: 'desktop-wohnzimmer-arbeitsplatz-2.tailnet-name-1234.ts.net',
    ip: '100.64.0.20',
    phone: false,
  },
  webcam: {
    status: 'ready',
    inUse: true,
    problem:
      'The webcam could not be registered: HRESULT_FROM_WIN32(ERROR_ACCESS_DENIED) C:\\ProgramData\\Iris\\iris_camera_0123456789abcdef.dll',
    name: 'Iris (Windows virtuelle Kamera)',
  },
  capture: {
    recording: 'paused',
    seconds: 37325,
    folder: '\\\\nas-wohnzimmer\\Freigaben\\Videos\\Aleksandra Wiśniewska-Kowalczyk\\Iris',
    room: 3000,
    low: true,
    choice: { quality: 'high', largest: 'full', snapshots: 'jpeg' },
    size: [3840, 2160],
    minute: { small: 300000000, standard: 600000000, high: 900000000 },
    saved: null,
    count: 3,
  },
}
let s: State,
  tell: (s: State) => void = () => {}
const PHASE: Record<string, Phase> = {
  stalled: 'reconnecting',
  steps: 'waiting',
  waitingTailscale: 'waiting',
  setTailscale: 'waiting',
  setPhone: 'waiting',
  setHttps: 'waiting',
  setScan: 'waiting',
  setTrust: 'waiting',
  setNumber: 'approval',
  setCamera: 'connecting',
}
const named = (n: string): State => ({
  ...base,
  ...(q.has('long') && long),
  ...variants[n],
  phase: PHASE[n] ?? (n as Phase),
})
s = named(q.get('s') ?? 'live')
const set = (p: Partial<State>) => {
  s = { ...s, ...p }
  tell(s)
}
let look: Partial<Look> = {},
  own: (() => Thumb) | null = null
const calls: unknown[] = []
Object.assign(window, {
  fake: {
    set,
    go: (n: string) => {
      s = named(n)
      tell(s)
    },
    calls,
    look: () => look,
    thumb: (f: () => Thumb) => {
      own = f
    },
    state: () => s,
  },
})
export const fake: Api = {
  subscribe(f) {
    tell = f
    f(s)
  },
  send(command) {
    // As the app gets it: what is undefined isn't there.
    const c: typeof command = JSON.parse(JSON.stringify(command))
    calls.push(c)
    if (c.do === 'webcamSetUp') {
      set({ webcam: { ...s.webcam, status: 'working' } })
      setTimeout(() => set({ webcam: { ...s.webcam, status: 'ready' } }), 600)
    }
    if (c.do === 'firewallAllow') setTimeout(() => set({ firewallBlocks: false }), 300)
    if (c.do === 'startWithWindows') set({ startsWithWindows: c.on })
    if (c.do === 'keepRunning') set({ keepsRunning: c.on })
    if (c.do === 'close') set({ askClose: false, ...(c.keep != null && { keepsRunning: c.keep }) })
    if (c.do === 'feed') set({ feed: c.on ? 'http://127.0.0.1:8481/0123456789abcdef0123456789abcdef' : null })
    if (c.do === 'connection') set(c.via === 'local' ? { useLocal: c.on } : { useTailscale: c.on })
    if (c.do === 'record') {
      const x = s.capture
      if (c.on) set({ capture: { ...x, recording: 'on', seconds: 0 } })
      else {
        set({ capture: { ...x, recording: 'saving' } })
        setTimeout(
          () => set({ capture: { ...s.capture, recording: 'off', count: s.capture.count + 1, saved: 'Iris 1.mp4' } }),
          400,
        )
      }
    }
    if (c.do === 'captureChoice') {
      const { quality, largest } = c.choice,
        [w, h] = s.picture ?? [1920, 1080],
        k = Math.min(1, { full: h, p1080: 1080, p720: 720 }[largest] / h),
        standard = Math.max(8e6, w * h * k * k * 6) * 7.5,
        minute = { small: standard / 2, standard, high: standard * 2 }
      set({
        capture: {
          ...s.capture,
          choice: c.choice,
          size: [w * k, h * k],
          minute,
          room: Math.round(4.85e12 / 60 / minute[quality]) * 60,
        },
      })
    }
    if (c.do === 'snapshot') {
      const end = s.capture.choice.snapshots === 'png' ? 'png' : 'jpg'
      setTimeout(() => set({ capture: { ...s.capture, count: s.capture.count + 1, saved: `Iris 1.${end}` } }), 80)
    }
    if (c.do === 'updateCheck') {
      set({ update: { is: 'checking' } })
      setTimeout(() => set({ update: { is: 'downloading', version: '0.2.0', percent: 40 } }), 300)
      setTimeout(() => set({ update: { is: 'ready', version: '0.2.0' } }), 900)
    }
    if (c.do === 'updateInstall') set({ update: { is: 'installing', version: '0.2.0' } })
    if (c.do === 'updateByItself') set({ updatesItself: c.on })
    if (c.do === 'webcamRemove') set({ webcam: { ...s.webcam, status: 'missing' } })
    if (c.do === 'camera' && c.lens && c.lens !== s.want.lens) {
      const m = c.lens === 'Auto' ? 0.5 : 1
      set({
        want: { ...s.want, lens: c.lens, zoom: c.zoom ?? null },
        camera: s.camera && {
          ...s.camera,
          lens: c.lens,
          zoom: c.zoom ?? 1,
          zoomRange: { min: m, max: 10, step: 0.1 },
          torchAvailable: c.lens !== 'Front',
        },
      })
    } else if (c.do === 'camera') set({ want: { ...s.want, ...c }, camera: s.camera && { ...s.camera, ...c } })
    if (c.do === 'mode')
      set({
        want: {
          ...s.want,
          mode: c.mode,
          ...{
            call: { width: 1920, height: 1080 },
            studio: { width: 3840, height: 2160 },
            remote: { width: 1280, height: 720 },
          }[c.mode],
          fps: 30,
        },
      })
    if (c.do === 'size') set({ want: { ...s.want, width: c.width, height: c.height, fps: c.fps } })
    if (c.do === 'showCode') set({ phase: 'waiting', code: { ...code!, via: c.via ?? 'local' }, canCloseCode: true })
    // The person clicks on this PC. What the phone does comes from the checks, or from fake.go in the console.
    const go = (n: string) => {
      const { webcam, again, devices } = s
      s = { ...named(n), webcam, ...(again && { again, devices }) }
      tell(s)
    }
    if (c.do === 'setUpAgain') {
      s = { ...s, again: true }
      go('firstRun')
    }
    if (c.do === 'reset') {
      s = { ...s, again: false }
      go('firstRun')
    }
    if (c.do === 'use' && s.phase === 'firstRun') go(c.via === 'local' ? 'setScan' : 'setTailscale')
    if (c.do === 'startOver') go('firstRun')
    if (c.do === 'decide' && (s.again || !s.devices.length)) {
      go(c.allow ? 'setCamera' : 'setScan')
      if (c.allow) set({ again: false })
    }
    if (c.do === 'certificateSteps' && !c.open) set({ steps: null, code })
    if (c.do === 'hideCode') ((s = named('live')), tell(s))
    if (c.do === 'revoke') set({ devices: s.devices.filter(d => d.id !== c.id) })
    if (c.do === 'rename') set({ devices: s.devices.map(d => (d.id === c.id ? { ...d, name: c.name } : d)) })
  },
  prefs: async () => JSON.parse(localStorage.getItem('prefs') ?? 'null'),
  savePrefs: p => localStorage.setItem('prefs', JSON.stringify(p)),
  look: l => {
    look = l
  },
  place: p => {
    calls.push({ do: 'place', ...p })
  },
  async thumb() {
    // The pictures for the guide bring their own, see scripts/pictures.mjs.
    if (own) return own()
    const width = 240,
      height = 135,
      rgba = new Uint8ClampedArray(width * height * 4)
    for (let y = 0; y < height; y++)
      for (let x = 0; x < width; x++) rgba.set([60 + x / 2, 70 + y, 120, 255], (y * width + x) * 4)
    return { width, height, rgba }
  },
}
