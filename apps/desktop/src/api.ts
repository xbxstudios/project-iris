import { invoke } from '@tauri-apps/api/core'
import { listen } from '@tauri-apps/api/event'
import type { Command, Look, Place, State } from './types'

// What Rust sends and accepts. `pnpm types` writes that file.
export type * from './types'
export type Tone = Pick<Look, 'brightness' | 'contrast' | 'saturation' | 'temperature'>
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
