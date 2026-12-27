import { getCurrentWindow } from '@tauri-apps/api/window'
import { useCallback, useEffect, useLayoutEffect, useRef, useState, type ReactNode } from 'react'
import { api, type Look, type Phase, type State, type Thumb } from './api'
import { CaptureBar } from './capture'
import { Closing } from './closing'
import { calm, Icon, Radios, vars, type IconName } from './controls'
import { besideText, keysOf, nine, nth, pressed, taken, type Action, type Keys, type Kind } from './keys'
import { BUILT_IN, PLAIN, type Preset } from './look'
import { message, Steps } from './messages'
import { FirstPicture, useOnboarding } from './onboarding'
import { ScenesPanel, send, type Scene } from './scenes'
import { Settings } from './settings'
import {
  CameraPanel,
  ImagePanel,
  lensFactor,
  PhonesPanel,
  PresetsPanel,
  QualityPanel,
  rate,
  tone,
  WebcamPanel,
  type PanelProps,
} from './panels'

const PANELS = {
  Camera: CameraPanel,
  Quality: QualityPanel,
  Image: ImagePanel,
  Presets: PresetsPanel,
  Scenes: ScenesPanel,
  Webcam: WebcamPanel,
  Phones: PhonesPanel,
}
type Tab = keyof typeof PANELS
const TABS = Object.keys(PANELS) as Tab[]
type Prefs = {
  open: boolean
  tab: Tab
  look: Look
  own: Preset[]
  scenes: Scene[]
  scene: string | null
  welcomed: boolean
  /** The shortcuts that were changed. */
  keys: Partial<Keys>
}
const FIRST: Prefs = {
  open: true,
  tab: 'Camera',
  look: PLAIN,
  own: [],
  scenes: [],
  scene: null,
  welcomed: false,
  keys: {},
}

const STATUS: Record<Phase, [string, string]> = {
  live: ['ok', 'connected'],
  weak: ['warn', 'Weak connection'],
  reconnecting: ['warn', 'Reconnecting'],
  background: ['warn', 'Camera paused'],
  stopped: ['', 'Camera stopped'],
  denied: ['bad', 'No camera access'],
  cameraFailed: ['bad', 'Camera problem'],
  firstRun: ['', 'Not set up'],
  waiting: ['', 'No phone connected'],
  approval: ['warn', 'New phone'],
  connecting: ['', 'Connecting'],
  error: ['bad', 'Not running'],
}
const QUICK = [0.5, 1, 2, 3, 5]
const TOP = 48,
  RIGHT = 12,
  BOTTOM = 44,
  SHUT = 72,
  OPEN = 356,
  ROUND = 10

// The native video takes as long, see GLIDE in crates/iris-media/src/glide.rs.
const GLIDE = 400
/** Lets something come from `dx`, `dy` pixels away. If it is still on its way, it turns around from where it is. */
function ride(n: Element | null | undefined, dx: number, dy = 0) {
  if (!n || (!dx && !dy)) return
  const [x = 0, y = 0] = getComputedStyle(n)
    .translate.split(' ')
    .map(v => parseFloat(v) || 0)
  for (const a of n.getAnimations()) if (a.id === 'ride') a.cancel()
  const easing = getComputedStyle(document.documentElement).getPropertyValue('--smooth')
  n.animate([{ translate: `${dx + x}px ${dy + y}px` }, { translate: '0px 0px' }], {
    duration: GLIDE,
    easing,
    id: 'ride',
  })
}

/** How long the mouse has to be still before the controls leave the picture alone. */
const STILL = 3000
/** True while nobody touches the mouse or the keyboard. Resting on a control, or having the keyboard on one, keeps them. */
function useStill(on: boolean) {
  const [still, setStill] = useState(false)
  useEffect(() => {
    if (!on) return
    let timer = 0,
      at = ''
    const used = () =>
      document.querySelector('.wbtns:hover, .rail button:hover, .dock button:hover, .zooms:hover, .win :focus-visible')
    const wait = () => {
      clearTimeout(timer)
      timer = window.setTimeout(() => (used() ? wait() : setStill(true)), STILL)
    }
    const wake = (e: Event) => {
      // Browsers also report a move when only the page under the mouse changed.
      if (e instanceof PointerEvent && e.type === 'pointermove') {
        const now = e.screenX + ' ' + e.screenY
        if (now === at) return
        at = now
      }
      setStill(false)
      wait()
    }
    const events = ['pointermove', 'pointerdown', 'wheel', 'keydown', 'focusin']
    for (const n of events) addEventListener(n, wake, { passive: true })
    wait()
    return () => {
      clearTimeout(timer)
      for (const n of events) removeEventListener(n, wake)
      setStill(false)
    }
  }, [on])
  return on && still
}

/** Tells the native video where to go. The panel, the background and everything on the video move with it as one piece. */
function usePlacement(open: boolean, solo: boolean, picture: [number, number] | null) {
  const [win, setWin] = useState([innerWidth, innerHeight, devicePixelRatio])
  useEffect(() => {
    const f = () => setWin([innerWidth, innerHeight, devicePixelRatio])
    addEventListener('resize', f)
    return () => removeEventListener('resize', f)
  }, [])
  const [w, h, dpr] = win,
    left = solo ? RIGHT : open ? OPEN : SHUT,
    bottom = solo ? RIGHT : BOTTOM,
    sw = Math.max(80, w - left - RIGHT),
    sh = Math.max(60, h - TOP - bottom)
  const shape = picture ? picture[0] / picture[1] : 16 / 9,
    fw = Math.min(sw, sh * shape),
    fh = fw / shape
  const fit = { left: (sw - fw) / 2, top: (sh - fh) / 2, width: fw, height: fh }
  const last = useRef<{ left: number; x: number; y: number; w: number; h: number } | null>(null),
    stage = useRef<HTMLElement>(null)
  const x = left + fit.left,
    y = TOP + fit.top
  useLayoutEffect(() => {
    const old = last.current,
      glide = !!old && old.left !== left && !calm()
    last.current = { left, x, y, w: fw, h: fh }
    api.place({
      x: Math.round(x * dpr),
      y: Math.round(y * dpr),
      w: Math.round(fw * dpr),
      h: Math.round(fh * dpr),
      radius: ROUND * dpr,
      stage: [left, TOP, left + sw, TOP + sh].map(v => Math.round(v * dpr)) as [number, number, number, number],
      glide,
    })
    if (!glide) {
      // Without a glide everything is in its new place at once, also what was still on its way.
      if (old && old.left !== left) for (const a of document.getAnimations()) if (a.id === 'ride') a.cancel()
      return
    }
    const by = old.left - left
    for (const n of document.querySelectorAll('.back > *, .stats')) ride(n, by)
    // The panel stays fastened to the left edge of the stage. A message stays in its middle.
    if (!solo && old.left !== RIGHT) ride(document.querySelector('.panel'), by)
    ride(stage.current?.querySelector('.msgs'), by / 2)
    for (const n of stage.current?.querySelectorAll<HTMLElement>('[data-ride]') ?? []) {
      // Each one is fastened to an edge or the middle of the picture, so it follows that point.
      const [ax, ay] = n.dataset.ride!.split(' ').map(Number)
      ride(n, old.x + old.w * ax - x - fw * ax, old.y + old.h * ay - y - fh * ay)
    }
  }, [left, x, y, fw, fh, sw, sh, dpr])
  return { stage, left, bottom, fit }
}

/** The window can also be maximized by dragging it or with the keyboard, so its size tells. */
function useMaximized() {
  const [on, setOn] = useState(false)
  useEffect(() => {
    // `pnpm dev` in a browser has no window of its own.
    if (!('__TAURI_INTERNALS__' in window)) return
    const look = () => void getCurrentWindow().isMaximized().then(setOn, console.error)
    look()
    addEventListener('resize', look)
    return () => removeEventListener('resize', look)
  }, [])
  return on
}

/** A small copy of the picture, only while a panel shows it. */
function useThumb(every: number | null) {
  const [t, setT] = useState<Thumb | null>(null)
  useEffect(() => {
    if (!every) return
    let on = true,
      id = 0
    const go = async () => {
      try {
        const n = await api.thumb()
        if (on && n) setT(n)
      } catch (e) {
        console.error(e)
      }
      if (on) id = window.setTimeout(go, every)
    }
    void go()
    return () => {
      on = false
      clearTimeout(id)
    }
  }, [every])
  return t
}

/** Keeps the message that is leaving on screen while it fades. */
function Messages({ id, children }: { id: string; children: ReactNode }) {
  const [old, setOld] = useState<{ id: string; node: ReactNode } | null>(null),
    last = useRef({ id, node: children })
  useLayoutEffect(() => {
    if (last.current.id !== id && last.current.node) {
      const gone = last.current
      setOld(gone)
      const t = setTimeout(() => setOld(o => (o === gone ? null : o)), calm() ? 0 : 160)
      last.current = { id, node: children }
      return () => {
        clearTimeout(t)
        setOld(o => (o === gone ? null : o))
      }
    }
  }, [id])
  useLayoutEffect(() => {
    if (last.current.id === id) last.current.node = children
  })
  return (
    <div className="msgs">
      {old && (
        <div key={old.id} className="msg out" inert>
          {old.node}
        </div>
      )}
      {children && (
        <div key={id} className="msg" role="status">
          {children}
        </div>
      )}
    </div>
  )
}

export function App() {
  const [s, setS] = useState<State | null>(null),
    [prefs, setPrefs] = useState<Prefs | null>(null),
    [toast, setToast] = useState<{ t: string; on: boolean }>({ t: '', on: false })
  useEffect(() => {
    api.subscribe(setS)
    api.prefs().then(
      // Saved before there was an onboarding: this person knows the app.
      p => setPrefs({ ...FIRST, open: innerWidth >= 900, welcomed: !!p, ...(p as Partial<Prefs> | null) }),
      () => setPrefs(FIRST),
    )
  }, [])
  if (!s || !prefs) return null
  return <Main {...{ s, prefs, setPrefs, toast, setToast }} />
}

type MainProps = {
  s: State
  prefs: Prefs
  setPrefs(f: (p: Prefs | null) => Prefs | null): void
  toast: { t: string; on: boolean }
  setToast(f: { t: string; on: boolean } | ((o: { t: string; on: boolean }) => { t: string; on: boolean })): void
}
function Main({ s, prefs, setPrefs, toast, setToast }: MainProps) {
  const { tab, look, own, scenes, scene } = prefs,
    live = s.phase === 'live' || s.phase === 'weak',
    held = s.phase === 'reconnecting' || s.phase === 'background' || s.phase === 'stopped'
  const [settings, setSettings] = useState(false)
  // The picture can be gone for a moment while the phone changes its lens, or for good with a lens that gives none. The phone
  // still listens then, so the next choice must get through.
  const reachable = live || (s.phase === 'reconnecting' && s.camera?.status === 'live')
  const usable = (t: Tab) => reachable || ((t === 'Phones' || t === 'Webcam') && s.phase !== 'firstRun')
  // Alone on the stage until the first picture. Someone with a paired phone never gets here.
  const solo = !prefs.welcomed || s.phase === 'firstRun'
  const open = prefs.open && usable(tab) && !solo
  const change = useCallback((p: Partial<Prefs>) => setPrefs(o => o && { ...o, ...p }), [setPrefs])
  const setLook = useCallback((p: Partial<Look>) => setPrefs(o => o && { ...o, look: { ...o.look, ...p } }), [setPrefs])
  const presets = [...BUILT_IN, ...own],
    keys = keysOf(prefs.keys)
  const opened = useRef(false)
  useLayoutEffect(() => {
    if (s.phase === 'firstRun') change({ welcomed: false })
    else if (s.devices.length && !s.again && (!opened.current || s.phase === 'waiting')) change({ welcomed: true })
    opened.current = true
  }, [s.phase, s.devices.length, s.again, change])
  const welcome = useOnboarding(s, solo, s.steps && <Steps s={s} />, () => {
    change({ welcomed: true })
    api.send({ do: 'hideCode' })
  })

  useEffect(() => {
    document.title = s.app
  }, [s.app])
  useEffect(() => api.look(look), [look])
  useEffect(() => {
    const t = setTimeout(() => api.savePrefs(prefs), 250)
    return () => clearTimeout(t)
  }, [prefs])

  const timer = useRef(0)
  const say = useCallback(
    (t: string) => {
      clearTimeout(timer.current)
      setToast({ t, on: true })
      // Long enough to read it.
      const ms = Math.min(9000, Math.max(2600, 1200 + t.length * 60))
      timer.current = window.setTimeout(() => setToast(o => ({ ...o, on: false })), ms)
    },
    [setToast],
  )
  // Once for each problem. It stays in the state, and must not come back whenever the phone reconnects.
  const told = useRef<string | null>(null)
  useEffect(() => {
    if (s.phase === 'error') return
    if (s.problem && s.problem !== told.current) say(s.problem)
    told.current = s.problem
  }, [s.problem, s.phase, say])
  const weak = s.phase === 'weak',
    kept = useRef('')
  // News goes first, also on a weak connection. The last text stays while the pill fades.
  const notice = (kept.current = toast.on
    ? toast.t
    : weak
      ? 'Weak connection. The picture may lose detail.'
      : kept.current)

  const rail = useRef<HTMLElement>(null),
    body = useRef<HTMLDivElement>(null),
    shown = useRef(tab)
  const useScene = (x: Scene) => {
    change({ look: x.look, scene: x.id })
    say(send(x, s))
  }
  const pick = (t: Tab) => change(open && tab === t ? { open: false } : { open: true, tab: t })
  const run = (a: Action) => {
    const n = nth(a),
      r = s.capture.recording
    if (n?.kind === 'preset') {
      const x = presets[n.i]
      if (x && reachable) {
        setLook(tone(x))
        say(x.name)
      }
    } else if (n) {
      const x = scenes[n.i]
      if (x && reachable) useScene(x)
    } else if (a === 'snapshot') {
      if (live) api.send({ do: 'snapshot' })
    } else if (r === 'on' || r === 'paused') api.send({ do: 'record', on: false })
    else if (live && r === 'off') api.send({ do: 'record', on: true })
  }
  useEffect(() => {
    const down = (e: KeyboardEvent) => {
      if (settings || solo || s.askClose) return
      const key = pressed(e),
        action = key && taken(keys, key)
      if (action && (besideText(key) || !(e.target as Element).closest?.('input:not([type=range]),dialog'))) {
        e.preventDefault()
        if (!e.repeat) run(action)
      } else if (e.key === 'Escape' && open) {
        change({ open: false })
        rail.current?.querySelector<HTMLElement>(`[data-t=${tab}]`)?.focus()
      }
    }
    addEventListener('keydown', down)
    return () => removeEventListener('keydown', down)
  })
  useLayoutEffect(() => {
    const dir = TABS.indexOf(tab) >= TABS.indexOf(shown.current) ? 1 : -1
    if (shown.current !== tab && open && !calm())
      body.current?.animate(
        [
          { opacity: 0, transform: `translateY(${dir * 8}px)` },
          { opacity: 1, transform: 'none' },
        ],
        { duration: 180, easing: 'cubic-bezier(.23,1,.32,1)' },
      )
    shown.current = tab
  }, [tab, open])

  const still = useStill(live && !open && !solo && !settings && !s.askClose)
  const { stage, left, bottom, fit } = usePlacement(open, solo, s.picture)
  const thumb = useThumb(live && open ? (tab === 'Camera' ? 200 : tab === 'Presets' ? 1000 : null) : null)
  const Panel = PANELS[tab],
    props: PanelProps = {
      s,
      look,
      setLook,
      presets,
      setPresets: p => change({ own: p.filter(x => x.own) }),
      scenes,
      scene,
      setScenes: (scenes, scene) => change({ scenes, scene }),
      useScene,
      thumb,
      keys,
      say,
    }

  const listed = (kind: Kind, of: { name: string }[]) =>
    nine(kind).flatMap((a, i) => (of[i] && keys[a] ? [{ name: of[i].name, key: keys[a] }] : []))
  const keyed: Partial<Record<Tab, { title: string; of: { name: string; key: string }[] }>> = {
    Presets: { title: 'Preset shortcuts', of: listed('preset', presets) },
    Scenes: { title: 'Scene shortcuts', of: listed('scene', scenes) },
  }

  // The buttons show the magnification people know from the Camera app. Each lens counts its own zoom from 1.
  const z = s.camera?.zoomRange,
    f = lensFactor(s.camera),
    quick = z ? QUICK.filter(q => q >= z.min * f && q <= z.max * f) : [],
    zoom = s.want.zoom ?? s.camera?.zoom ?? 1
  const wheel = (e: React.WheelEvent) => {
    if (live && z)
      api.send({ do: 'camera', zoom: +Math.min(z.max, Math.max(z.min, zoom - Math.sign(e.deltaY) * 0.1)).toFixed(1) })
  }
  const [color, text] = STATUS[s.phase],
    name = s.devices.find(d => d.id === s.connected)?.name ?? 'Phone',
    t = s.stats
  // The finished picture, turned and cropped as it is shown. The camera's own size says nothing about that.
  const [across, down] = s.picture ?? [t?.width, t?.height]
  const stats =
    live && t?.width
      ? [
          `${across} × ${down}`,
          `${t.fps.toFixed(0)} fps`,
          rate(t.kbps),
          t.rttMs != null && `${Math.round(t.rttMs)} ms round trip`,
          t.path === 'tailscale' && 'Tailscale',
          s.webcam.inUse && 'Webcam in use',
        ]
          .filter(Boolean)
          .join('  ·  ')
      : ''
  const win =
    <T extends 'minimize' | 'toggleMaximize' | 'close'>(k: T) =>
    () =>
      void getCurrentWindow()[k]()

  const maximized = useMaximized()

  return (
    <div
      className={[
        'win',
        open && 'open',
        solo && 'solo',
        live && 'live',
        held && s.picture && 'held',
        still && 'still',
        !live && !(held && s.picture) && 'nofeed',
      ]
        .filter(Boolean)
        .join(' ')}
    >
      <header className="title" data-tauri-drag-region>
        <b data-tauri-drag-region>{s.app}</b>
        <span className="status" role="status" data-tauri-drag-region>
          <i className={'dot ' + color} />
          <span data-tauri-drag-region>{s.phase === 'live' ? `${name} ${text}` : text}</span>
        </span>
        <div className="wbtns">
          <button aria-label="Minimize" tabIndex={-1} onClick={win('minimize')}>
            <svg viewBox="0 0 10 10">
              <path d="M0 5h10" />
            </svg>
          </button>
          <button aria-label={maximized ? 'Restore' : 'Maximize'} tabIndex={-1} onClick={win('toggleMaximize')}>
            <svg viewBox="0 0 10 10">
              {maximized ? (
                <>
                  <rect x=".5" y="2.5" width="7" height="7" rx="1.5" />
                  <path d="M2.5 .5H8A1.5 1.5 0 0 1 9.5 2v5.5" />
                </>
              ) : (
                <rect x=".5" y=".5" width="9" height="9" rx="1.5" />
              )}
            </svg>
          </button>
          <button className="x" aria-label="Close" tabIndex={-1} onClick={win('close')}>
            <svg viewBox="0 0 10 10">
              <path d="M0 0l10 10M10 0L0 10" />
            </svg>
          </button>
        </div>
      </header>

      <nav className="rail" ref={rail} aria-label="Controls" inert={solo}>
        <span className="rail-thumb" aria-hidden="true" style={vars({ '--i': TABS.indexOf(tab) })} />
        {TABS.map(x => (
          <div key={x} className="tab">
            <button
              data-t={x}
              aria-controls="panel"
              aria-expanded={open && tab === x}
              disabled={!usable(x)}
              onClick={() => pick(x)}
            >
              <Icon name={x as IconName} />
              <span>{x}</span>
            </button>
            {!!keyed[x]?.of.length && usable(x) && !(open && tab === x) && (
              <div className="tip" role="tooltip">
                <h3>{keyed[x].title}</h3>
                {keyed[x].of.map((q, i) => (
                  <div key={i}>
                    <span>{q.name}</span>
                    <kbd>{q.key}</kbd>
                  </div>
                ))}
              </div>
            )}
          </div>
        ))}
        <div className="tab last">
          <button
            data-t="Settings"
            className={s.update.is === 'ready' ? 'news' : ''}
            aria-label={s.update.is === 'ready' ? 'Settings, update ready' : undefined}
            aria-haspopup="dialog"
            onClick={() => setSettings(true)}
          >
            <Icon name="Settings" />
            <span>{s.update.is === 'ready' ? 'Update' : 'Settings'}</span>
          </button>
        </div>
      </nav>
      <div className="drawer">
        <aside className="panel" id="panel" aria-label={tab} inert={!open}>
          <div className="panel-body" ref={body}>
            <Panel {...props} />
          </div>
        </aside>
      </div>

      {/* Reaches under the panel, so that only its left edge has to move. */}
      <div className="back" style={{ left: RIGHT, top: TOP, right: RIGHT, bottom }}>
        <div className="screen" style={{ left: left - RIGHT }} />
        <div className="veil" style={{ left: left - RIGHT }} />
      </div>

      <section
        className="stage"
        ref={stage}
        aria-label="Preview"
        style={{ left, top: TOP, right: RIGHT, bottom }}
        onWheel={wheel}
      >
        <div className="fit" style={fit}>
          {quick.length > 1 && (
            <div className="seat">
              <div data-ride=".5 1">
                <Radios
                  kind="zooms glass"
                  label="Quick zoom"
                  value={+(zoom * f).toFixed(2)}
                  onChange={v => api.send({ do: 'camera', zoom: v / f })}
                  options={quick.map(q => ({ value: q, label: q === 0.5 ? '.5' : q + '×' }))}
                />
              </div>
            </div>
          )}
          <div className="top" data-ride="0 0">
            <div className={'pill glass' + (toast.on || weak ? ' on' : '')} role={settings ? undefined : 'status'}>
              {notice}
            </div>
          </div>
        </div>
        <Messages id={welcome?.[0] ?? s.phase + (s.firewallBlocks ? '-blocked' : s.steps ? '-steps' : '')}>
          {welcome ? welcome[1] : message(s, say)}
        </Messages>
        {solo && live && <FirstPicture s={s} bottom={fit.top} done={() => change({ welcomed: true })} />}
      </section>
      <Settings
        s={s}
        say={say}
        toast={toast}
        open={settings}
        onClose={() => setSettings(false)}
        keys={{ own: prefs.keys, setOwn: keys => change({ keys }), scenes, presets }}
        restart={{
          setUp: () => {
            setSettings(false)
            api.send({ do: 'setUpAgain' })
          },
          reset: () => {
            setSettings(false)
            api.send({ do: 'reset' })
            setPrefs(() => ({ ...FIRST, open: innerWidth >= 900 }))
          },
        }}
        go={t => {
          setSettings(false)
          if (usable(t)) change({ open: true, tab: t })
        }}
      />
      <Closing s={s} />
      <footer className="dock" hidden={solo} style={{ left, right: RIGHT, height: BOTTOM }}>
        <span className="stats" title={stats || undefined}>
          {stats}
        </span>
        {!solo && (live || held || s.capture.recording !== 'off' || !!s.capture.count) && (
          <CaptureBar {...{ s, live, say, keys }} />
        )}
      </footer>
    </div>
  )
}
