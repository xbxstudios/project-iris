import { invoke } from '@tauri-apps/api/core'
import { listen } from '@tauri-apps/api/event'

export type Via = 'tailscale' | 'local'
export type Mode = 'call' | 'studio' | 'remote'
export type Phase =
  | 'firstRun'
  | 'waiting'
  | 'approval'
  | 'connecting'
  | 'live'
  | 'weak'
  | 'reconnecting'
  | 'background'
  | 'stopped'
  | 'denied'
  | 'cameraFailed'
  | 'error'
export type Lens = {
  id: string
  label: string
  front: boolean
  kind: 'auto' | 'ultraWide' | 'wide' | 'telephoto' | 'front' | 'other'
  factor: number | null
}
export type Webcam = {
  status: 'missing' | 'outdated' | 'working' | 'ready'
  inUse: boolean
  problem: string | null
  name: string
}
export type Camera = {
  status: string
  detail?: string | null
  lenses: Lens[]
  lens: string | null
  zoomRange: { min: number; max: number; step: number } | null
  zoom: number | null
  torchAvailable: boolean
  torch: boolean
  whiteBalanceLock: boolean
  whiteBalanceLocked: boolean
  width: number
  height: number
  fps: number
}
export type Device = { id: string; name: string; added: number; lastSeen: number }
export type Update =
  | { is: 'off' | 'idle' | 'checking' | 'latest' }
  | { is: 'downloading'; version: string; percent: number | null }
  | { is: 'ready' | 'installing'; version: string }
  | { is: 'failed'; problem: 'offline' | 'noRelease' | 'signature' | 'other' }
export type Capture = {
  recording: 'off' | 'on' | 'paused' | 'saving'
  seconds: number
  folder: string
  room: number | null
  low: boolean
  saved: string | null
  count: number
}
export type State = {
  app: string
  linux: boolean
  phase: Phase
  problem: string | null
  code: { url: string; qr: string; via: Via; expires: number } | null
  steps: { url: string; qr: string; name: string } | null
  approval: { id: string; name: string; digits: string } | null
  devices: Device[]
  connected: string | null
  camera: Camera | null
  want: {
    mode: Mode
    width: number
    height: number
    fps: number
    lens: string | null
    zoom: number | null
    torch: boolean
    whiteBalanceLocked: boolean
  }
  stats: {
    width: number
    height: number
    fps: number
    kbps: number
    receiveMs: number
    rttMs: number | null
    lossPercent: number
    path: string
  } | null
  picture: [number, number] | null
  useTailscale: boolean
  useLocal: boolean
  prefer: Via | null
  tailscale: { state: 'notInstalled' | 'signedOut' | 'stopped' | 'noHttps' | 'ready'; name?: string } | null
  lan: string | null
  canCloseCode: boolean
  webcam: Webcam
  firewallBlocks: boolean
  startsWithWindows: boolean
  version: string
  update: Update
  updatesItself: boolean
  capture: Capture
  feed: string | null
  feedWatched: boolean
}
export type Command =
  | { do: 'use'; via: Via }
  | { do: 'showCode'; via?: Via }
  | { do: 'hideCode' }
  | { do: 'certificateSteps'; open: boolean }
  | { do: 'decide'; id: string; allow: boolean }
  | { do: 'rename'; id: string; name: string }
  | { do: 'revoke'; id: string }
  | { do: 'mode'; mode: Mode }
  | { do: 'size'; width: number; height: number; fps: number }
  | { do: 'camera'; lens?: string; zoom?: number; torch?: boolean; whiteBalanceLocked?: boolean }
  | { do: 'retry' }
  | { do: 'webcamSetUp' }
  | { do: 'webcamRemove' }
  | { do: 'firewallAllow' }
  | { do: 'connection'; via: Via; on: boolean }
  | { do: 'startWithWindows'; on: boolean }
  | { do: 'feed'; on: boolean }
  | { do: 'open'; what: 'source' | 'releases' | 'data' }
  | { do: 'updateCheck' }
  | { do: 'updateInstall' }
  | { do: 'updateByItself'; on: boolean }
  | { do: 'record'; on: boolean }
  | { do: 'snapshot' }
  | { do: 'chooseFolder' }
  | { do: 'showCaptures' }
export type Tone = { brightness: number; contrast: number; saturation: number; temperature: number }
export type Look = Tone & { aspect: number | null; zoom: number; x: number; y: number; turns: number; mirror: boolean }
export type Place = { x: number; y: number; w: number; h: number; radius: number; glide: boolean }
export type Thumb = { width: number; height: number; rgba: Uint8ClampedArray<ArrayBuffer> }

export interface Api {
  subscribe(f: (s: State) => void): void
  send(c: Command): void
  prefs(): Promise<unknown>
  savePrefs(p: unknown): void
  look(l: Look): void
  place(p: Place): void
  thumb(): Promise<Thumb | null>
}

/** Sends only the newest value while an earlier one is still on its way. */
function latest<T>(send: (v: T) => Promise<unknown>) {
  let busy = false,
    next: { v: T } | null = null
  const go = async (v: T) => {
    if (busy) {
      next = { v }
      return
    }
    busy = true
    try {
      await send(v)
    } catch (e) {
      console.error(e)
    } finally {
      busy = false
      if (next) {
        const n = next
        next = null
        void go(n.v)
      }
    }
  }
  return (v: T) => void go(v)
}

const desktop: Api = {
  subscribe(f) {
    void listen<State>('state', e => f(e.payload))
      .then(() => invoke<State>('state'))
      .then(f)
  },
  send: c => void invoke('command', { c }),
  prefs: () => invoke('prefs'),
  savePrefs: p => void invoke('save_prefs', { prefs: p }),
  look: latest(look => invoke('look', { look })),
  place: latest(place => invoke('place', { place })),
  async thumb() {
    const b = await invoke<ArrayBuffer>('thumb')
    if (b.byteLength < 8) return null
    const d = new DataView(b)
    return { width: d.getUint32(0, true), height: d.getUint32(4, true), rgba: new Uint8ClampedArray(b, 8) }
  },
}

// Outside the app window (`pnpm dev` in a browser) a simulated phone stands in. Production builds leave it out.
export const api: Api =
  import.meta.env.DEV && !('__TAURI_INTERNALS__' in window) ? (await import('./fake')).fake : desktop
