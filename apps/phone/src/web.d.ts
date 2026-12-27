// What Safari and Chromium offer, but TypeScript's own list of web features leaves out.

interface Navigator {
  /** Only in Safari: true in a Home Screen app. */
  readonly standalone?: boolean
  /** Only in Chromium. */
  readonly userAgentData?: { getHighEntropyValues(names: string[]): Promise<{ model?: string }> }
}
interface MediaTrackCapabilities {
  zoom?: { min: number; max: number; step?: number }
  torch?: boolean
  whiteBalanceMode?: string[]
}
interface MediaTrackSettings {
  zoom?: number
  torch?: boolean
  whiteBalanceMode?: string
}
interface MediaTrackConstraintSet {
  zoom?: number
  torch?: boolean
  whiteBalanceMode?: string
}
