// Generated from the Rust types. Don't edit it: change them and run `pnpm types`.

export const PROTOCOL = 1

export type ByeReason = 'revoked' | 'replaced' | 'closing'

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

export type ClientInfo = { kind: string; version: string }

export type ClientMsg =
  | { t: 'hello'; protocol: number; client: ClientInfo }
  | { t: 'offer'; sdp: string }
  | ({ t: 'camera' } & Camera)

export type ErrorCode = 'unsupportedProtocol' | 'badMessage' | 'mediaFailed'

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

export type Mode = 'call' | 'studio' | 'remote'

export type Range = { min: number; max: number; step: number }

export type ServerMsg =
  | { t: 'welcome'; protocol: number; app: string; want: CameraRequest }
  | { t: 'answer'; sdp: string }
  | ({ t: 'want' } & CameraRequest)
  | { t: 'error'; code: ErrorCode; message: string }
  | { t: 'bye'; reason: ByeReason }
