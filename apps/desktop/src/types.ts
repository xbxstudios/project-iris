// Generated from the Rust types. Don't edit it: change them and run `pnpm types`.

export type Approval = { id: string; name: string; digits: string }

/**
 * What the phone's camera can do and is doing right now. `None` means the phone does not offer it.
 */
export type Camera = {
  status: CameraStatus
  detail: string | null
  lenses: Array<Lens>
  lens: string | null
  zoomRange: Range | null
  zoom: number | null
  torchAvailable: boolean
  torch: boolean
  whiteBalanceLock: boolean
  whiteBalanceLocked: boolean
  width: number
  height: number
  fps: number
  /**
   * The change was made on the phone, so the PC takes over lens, zoom and torch from this report.
   */
  chosenHere: boolean
}

export type CameraRequest = {
  mode: Mode
  width: number
  height: number
  fps: number
  lens: string | null
  zoom: number | null
  torch: boolean
  whiteBalanceLocked: boolean
  /**
   * Starting guess for the video bitrate. Browsers otherwise begin near 0.3 Mbit/s and take many seconds to climb.
   */
  startKbps: number
  maxKbps: number
}

export type CameraStatus = 'starting' | 'live' | 'paused' | 'stopped' | 'denied' | 'failed'

export type Capture = {
  recording: Recording
  seconds: number
  folder: string
  /**
   * Seconds of recording that still fit, in the size the camera has now.
   */
  room: number | null
  low: boolean
  choice: CaptureChoice
  /**
   * The size a recording would get now, and what a minute of it needs.
   */
  size: [number, number] | null
  minute: Minute | null
  /**
   * Name of the newest file, and how many there were since the start, so the interface notices each one.
   */
  saved: string | null
  count: number
}

/**
 * What the user chose for recordings and snapshots.
 */
export type CaptureChoice = { quality: Quality; largest: Largest; snapshots: SnapshotKind }

export type Code = { url: string; qr: string; via: Via; expires: number }

/**
 * What the interface can ask for.
 */
export type Command =
  | { do: 'use'; via: Via }
  | { do: 'showCode'; via?: Via }
  | { do: 'hideCode' }
  | { do: 'startOver' }
  | { do: 'setUpAgain' }
  | { do: 'reset' }
  | { do: 'certificateSteps'; open: boolean }
  | { do: 'decide'; id: string; allow: boolean }
  | { do: 'rename'; id: string; name: string }
  | { do: 'revoke'; id: string }
  | { do: 'mode'; mode: Mode }
  | { do: 'size'; width: number; height: number; fps: number }
  | { do: 'camera'; lens?: string; zoom?: number; torch?: boolean; whiteBalanceLocked?: boolean }
  | { do: 'webcamSetUp' }
  | { do: 'webcamRemove' }
  | { do: 'firewallAllow' }
  | { do: 'connection'; via: Via; on: boolean }
  | { do: 'startWithWindows'; on: boolean }
  | { do: 'keepRunning'; on: boolean }
  | { do: 'close'; keep?: boolean }
  | { do: 'feed'; on: boolean }
  | { do: 'open'; what: Page }
  | { do: 'updateCheck' }
  | { do: 'updateInstall' }
  | { do: 'updateByItself'; on: boolean }
  | { do: 'record'; on: boolean }
  | { do: 'snapshot' }
  | { do: 'captureChoice'; choice: CaptureChoice }
  | { do: 'chooseFolder' }
  | { do: 'showCaptures' }
  | { do: 'retry' }

export type Device = { id: string; name: string; added: number; lastSeen: number }

/**
 * The most lines a recording gets. A smaller picture stays as it is.
 */
export type Largest = 'full' | 'p1080' | 'p720'

export type Lens = {
  id: string
  label: string
  front: boolean
  kind: LensKind
  /**
   * Magnification compared to the main camera, for example 0.5 for an ultra wide lens. `None` when the phone can't tell.
   */
  factor: number | null
}

export type LensKind = 'auto' | 'ultraWide' | 'wide' | 'telephoto' | 'front' | 'other'

/**
 * Sliders run from -50 to 50. Position runs from -1 to 1 and only matters when part of the picture is cut off.
 */
export type Look = {
  brightness: number
  contrast: number
  saturation: number
  temperature: number
  /**
   * Width divided by height. `None` keeps the camera's shape.
   */
  aspect: number | null
  zoom: number
  x: number
  y: number
  /**
   * Quarter turns clockwise.
   */
  turns: number
  mirror: boolean
}

/**
 * Bytes for a minute of recording in each quality.
 */
export type Minute = { small: number; standard: number; high: number }

export type Mode = 'call' | 'studio' | 'remote'

export type Page =
  | 'source'
  | 'author'
  | 'releases'
  | 'report'
  | 'licenses'
  | 'data'
  | 'log'
  | 'tailscaleDownload'
  | 'tailscaleDns'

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

/**
 * Where the picture belongs in the window, in physical pixels.
 */
export type Place = {
  x: number
  y: number
  w: number
  h: number
  radius: number
  /**
   * Left, top, right and bottom of the preview section around it. The blurred copy fills that and nothing else.
   */
  stage: [number, number, number, number]
  glide: boolean
}

export type Quality = 'small' | 'standard' | 'high'

export type Range = { min: number; max: number; step: number }

export type Recording = 'off' | 'on' | 'paused' | 'saving'

export type SnapshotKind = 'png' | 'jpeg'

export type State = {
  app: string
  /**
   * Some steps and words differ there.
   */
  linux: boolean
  phase: Phase
  problem: string | null
  /**
   * The setup was started again from the settings, and the user can still go back.
   */
  again: boolean
  code: Code | null
  steps: Steps | null
  approval: Approval | null
  devices: Array<Device>
  connected: string | null
  camera: Camera | null
  want: CameraRequest
  stats: Stats | null
  picture: [number, number] | null
  useTailscale: boolean
  useLocal: boolean
  prefer: Via | null
  tailscale: Tailscale | null
  lan: string | null
  canCloseCode: boolean
  webcam: Webcam
  firewallBlocks: boolean
  startsWithWindows: boolean
  /**
   * The desktop shows the tray icon. Without it, closing the window quits.
   */
  tray: boolean
  /**
   * Closing the window leaves the app in the tray.
   */
  keepsRunning: boolean
  /**
   * The window was closed for the first time, and the user should say what that means.
   */
  askClose: boolean
  /**
   * The packaged version, which is also what the updater compares.
   */
  version: string
  update: Update
  updatesItself: boolean
  capture: Capture
  /**
   * Where OBS finds the feed, while it is on.
   */
  feed: string | null
  feedWatched: boolean
}

/**
 * Measured on this PC once a second.
 */
export type Stats = {
  width: number
  height: number
  fps: number
  kbps: number
  /**
   * Time from the first packet of a frame to that frame being drawn.
   */
  receiveMs: number
  rttMs: number | null
  lossPercent: number
  /**
   * "local" or "tailscale".
   */
  path: string
}

export type Steps = {
  /**
   * One code for the certificate and for pairing. The phone's page explains the way.
   */
  url: string
  qr: string
  /**
   * Only the certificate, for doing it by hand.
   */
  byHand: string
  name: string
  /**
   * A phone opened one of them.
   */
  opened: boolean
}

export type Tailscale =
  | { state: 'notInstalled' }
  | { state: 'signedOut' }
  | { state: 'stopped' }
  | { state: 'noHttps'; name: string; phone: boolean }
  | { state: 'ready'; name: string; ip: string; phone: boolean }

export type Update =
  | { is: 'off' }
  | { is: 'idle' }
  | { is: 'checking' }
  | { is: 'latest' }
  | { is: 'downloading'; version: string; percent: number | null }
  | { is: 'ready'; version: string }
  | { is: 'installing'; version: string }
  | { is: 'failed'; problem: UpdateProblem }

export type UpdateProblem = 'offline' | 'noRelease' | 'signature' | 'other'

export type Via = 'tailscale' | 'local'

export type Webcam = {
  status: WebcamStatus
  inUse: boolean
  problem: string | null
  /**
   * As other apps list it.
   */
  name: string
}

export type WebcamStatus = 'missing' | 'outdated' | 'working' | 'ready'
