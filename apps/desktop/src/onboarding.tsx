// The way from the first start to the first picture. Every screen grows out of the tile before it.
import { useEffect, useLayoutEffect, useRef, useState, type MouseEvent, type ReactNode } from 'react'
import { api, type State, type Via } from './api'
import { Btn, calm, Icon, Qr, usePhoneKind } from './controls'
import appStore from './tailscale-app.svg?raw'
import playStore from './tailscale-play.svg?raw'

const LOG = 'Makes this PC’s name public in certificate logs.'
const curve = (n: string) => getComputedStyle(document.documentElement).getPropertyValue(n)

/* Motion */
type Spot = { x: number; y: number; w: number; h: number; color: string }
/** The tile that was on screen last. The next one starts from there, and so does the picture. */
let last: Spot | null = null
const spot = (n: Element, painted = n): Spot => {
  const r = n.getBoundingClientRect()
  return { x: r.x, y: r.y, w: r.width, h: r.height, color: getComputedStyle(painted).backgroundColor }
}
/** One surface that carries every step. Only its shape moves; what lies on it fades. */
function Tile({ id, kind = '', children }: { id: string; kind?: string; children: ReactNode }) {
  const root = useRef<HTMLDivElement>(null),
    back = useRef<HTMLElement>(null)
  useLayoutEffect(() => {
    const now = spot(root.current!, back.current!),
      old = last
    last = now
    if (!old || calm()) return
    back.current!.animate(
      [
        {
          transform: `translate(${old.x - now.x}px,${old.y - now.y}px) scale(${old.w / now.w},${old.h / now.h})`,
          backgroundColor: old.color,
        },
        { transform: 'none', backgroundColor: now.color },
      ],
      { duration: 560, easing: curve('--smooth') },
    )
  }, [id, kind])
  return (
    <div className={'tile ' + kind} ref={root}>
      <i className="tile-back" ref={back} />
      <div className="tile-in" key={id}>
        {children}
      </div>
    </div>
  )
}
const Tick = () => (
  <svg className="tick" viewBox="0 0 18 18" aria-hidden="true">
    <path pathLength={1} d="m3.8 9.6 3.3 3.4 7.1-8" />
  </svg>
)

/** PC and phone, at home or apart. The lines draw themselves once, then a signal runs along the link. */
const Drawing = ({ via }: { via: Via }) => {
  const [house, screen, foot, link] =
      via === 'local'
        ? ['M44 50 100 12l56 38v46H44z', 'M63 56h42v27H63z', 'M76 89h16', 'M122 70h-13']
        : ['M14 54 58 24l44 30v42H14z', 'M37 58h42v27H37z', 'M50 91h16', 'M158 52C142 22 104 28 86 62'],
    phone = via === 'local' ? { x: 126, y: 54, width: 18, height: 34 } : { x: 164, y: 50, width: 22, height: 42 }
  return (
    <svg className="drawing" viewBox="0 0 200 110" aria-hidden="true">
      <path className="ink" pathLength={1} d={house} />
      <path className="ink b" pathLength={1} d={screen} />
      <path className="ink b" pathLength={1} d={foot} />
      <rect className="ink c hot" pathLength={1} rx={4.5} {...phone} />
      <path className="link" d={link} />
      <path className="pulse" pathLength={100} d={link} />
    </svg>
  )
}
/** The guide's own drawing: each part lights up when its step is done. */
const LinkUp = ({ on, busy }: { on: boolean[]; busy: string }) => {
  const link = 'M163 44C152 12 78 8 57 52',
    lit = (x: boolean) => (x ? 'lit' : '')
  return (
    <svg className={'drawing link-up' + (on.every(Boolean) ? ' all' : '')} viewBox="0 0 200 150" aria-hidden="true">
      <g className={lit(on[0])}>
        <rect className="ink" pathLength={1} x="16" y="62" width="82" height="54" rx="6" />
        <path className="ink b" pathLength={1} d="M42 128h30" />
      </g>
      <g className={lit(on[1])}>
        <rect className="ink c" pathLength={1} x="144" y="52" width="38" height="76" rx="9" />
      </g>
      <path className="link" d={link} />
      <path className="pulse" pathLength={100} d={link} />
      {busy === 'install' && <path className="drop" d="M57 72v22M48 86l9 9 9-9" />}
      {busy === 'login' && (
        <g className="pop">
          <circle cx="57" cy="83" r="6" />
          <path d="M45 104c2-9 22-9 24 0" />
        </g>
      )}
      <g className={'lock ' + (on[2] ? 'lit' : busy === 'https' ? 'next' : '')}>
        <circle cx="110" cy="18" r="17" />
        <rect x="102.5" y="16" width="15" height="11" rx="2.5" />
        <path d={'M105.5 16v-3.5a4.5 4.5 0 0 1 9 0' + (on[2] ? 'V16' : '')} />
      </g>
    </svg>
  )
}

/* Screens */
const startOver = () => api.send({ do: 'startOver' })

function Doors({ s, leave }: { s: State; leave(): void }) {
  const go = (via: Via) => (e: MouseEvent) => {
    last = spot(e.currentTarget)
    api.send({ do: 'use', via })
  }
  const here = s.tailscale && s.tailscale.state !== 'notInstalled'
  return (
    <div className="wide">
      <h2>Where will you use your phone?</h2>
      <div className="doors">
        <button onClick={go('local')}>
          <Drawing via="local" />
          <b>At home</b>
          <em>Home network</em>
          <small>No account. You trust this PC once on the phone.</small>
        </button>
        <button onClick={go('tailscale')}>
          <Drawing via="tailscale" />
          <b>Anywhere</b>
          <em>Tailscale{here && ' · is on this PC'}</em>
          <small>Needs an account, and the app on both. {LOG}</small>
        </button>
      </div>
      {s.again && (
        <button className="quiet" onClick={leave}>
          Cancel
        </button>
      )}
    </div>
  )
}

/** What Tailscale still needs. This PC's Tailscale reports each step, so they tick themselves off. */
export function Guide({ s, skipped, skip, foot }: { s: State; skipped: boolean; skip(): void; foot: ReactNode }) {
  const [asked, setAsked] = useState(false),
    [android, kinds] = usePhoneKind()
  const t = s.tailscale,
    state = t?.state ?? 'stopped',
    on = guide(s, skipped),
    now = on.indexOf(false)
  const pc = {
    notInstalled: asked ? (
      <p className="busy">
        <i className="spin" /> Waiting for Tailscale on this PC
      </p>
    ) : (
      <p>Download Tailscale and install it.</p>
    ),
    signedOut: s.linux ? (
      <p>
        Run <b>sudo tailscale up</b> in a terminal and log in, or create an account.
      </p>
    ) : (
      <p>Log in from the Tailscale icon next to the clock, or create an account.</p>
    ),
    stopped: <p>Open Tailscale on this PC and connect.</p>,
  }[state as string]
  const steps: [string, string, ReactNode][] = [
    [
      'This PC',
      'Connected',
      <>
        {pc}
        {state === 'notInstalled' && (
          <Btn
            main={!asked}
            onClick={() => {
              setAsked(true)
              api.send({ do: 'open', what: 'tailscaleDownload' })
            }}
          >
            Get Tailscale
          </Btn>
        )}
      </>,
    ],
    [
      'Your phone',
      skipped ? '' : 'Connected',
      <>
        <p>
          Scan to get the app. Tap <b>Get Started</b>, then log in with the same account.
        </p>
        {kinds}
        <Btn onClick={skip}>It’s connected</Btn>
      </>,
    ],
    [
      'Secure address',
      'On',
      <>
        <p>
          Under DNS, turn on <b>MagicDNS</b> and <b>HTTPS Certificates</b>. The phone needs a secure page for the
          camera.
        </p>
        <Btn main onClick={() => api.send({ do: 'open', what: 'tailscaleDns' })}>
          Open Tailscale settings
        </Btn>
        <p className="note">{LOG}</p>
      </>,
    ],
  ]
  const busy = now === 0 ? (state === 'notInstalled' ? 'install' : 'login') : now === 2 ? 'https' : ''
  return (
    <div className="guide">
      <Tile id={now === 1 ? 'app' : 'link'} kind={now === 1 ? 'white' : ''}>
        {now === 1 ? (
          <Qr
            svg={android ? playStore : appStore}
            label={android ? 'Tailscale in the Play Store' : 'Tailscale in the App Store'}
          />
        ) : (
          <LinkUp on={on} busy={busy} />
        )}
      </Tile>
      <div className="side">
        <h2>{now !== -1 ? 'Set up Tailscale' : s.code ? 'Tailscale is ready' : 'Getting the certificate'}</h2>
        <ol className="walk">
          {steps.map(([title, done, body], i) => (
            <li
              key={title}
              className={on[i] ? 'done' : i === now ? 'now' : ''}
              aria-current={i === now ? 'step' : undefined}
            >
              <h3>
                <i>{on[i] ? <Tick /> : i + 1}</i>
                {title}
                {on[i] && <span>{done}</span>}
              </h3>
              <div className="fold" inert={i !== now}>
                <div>{body}</div>
              </div>
            </li>
          ))}
        </ol>
        {now === -1 && !s.code ? <p className="note">The first time can take a minute.</p> : foot}
      </div>
    </div>
  )
}
/** This PC, the phone, the secure address. */
function guide({ tailscale: t }: State, skipped: boolean) {
  const here = t?.state === 'noHttps' || t?.state === 'ready'
  return [here, skipped || (here && t.phone), t?.state === 'ready']
}

const Scan = ({ s, qr }: { s: State; qr: string }) => (
  <div>
    <Tile id="code" kind="white">
      <Qr svg={qr} label="Pairing QR code" />
    </Tile>
    <h2>Scan with your phone</h2>
    <p>{s.prefer === 'local' ? 'It guides you from there.' : 'Keep Tailscale on there.'}</p>
    {(!s.devices.length || s.again) && (
      <button className="quiet" onClick={startOver}>
        <Icon name={s.prefer === 'local' ? 'Home' : 'Tailscale'} />
        {s.prefer === 'local' ? 'Home network' : 'Tailscale'} · Change
      </button>
    )}
  </div>
)
/** The phone leads now. The PC only knows which part it is at. */
function Wait({ at, of, children }: { at: number; of: number; children?: ReactNode }) {
  return (
    <div>
      <Tile id="echo" kind="small echo">
        <Icon name="Phones" big />
      </Tile>
      <h2>Continue on your phone</h2>
      <div className="pips" role="img" aria-label={`Step ${at + 1} of ${of}`}>
        {Array.from({ length: of }, (_, i) => (
          <i key={i} className={i < at ? 'full' : i === at ? 'half' : ''} />
        ))}
      </div>
      {children && <div className="btns">{children}</div>}
    </div>
  )
}
const Digits = ({ s }: { s: State }) => {
  const { id, name, digits } = s.approval!
  return (
    <div>
      <div className="digits" role="group" aria-label={digits}>
        {[...digits].map((d, i) => (
          <b key={i}>{d}</b>
        ))}
      </div>
      <h2>Same number on the {name === 'Phone' ? 'phone' : name}?</h2>
      <div className="btns">
        <Btn main onClick={() => api.send({ do: 'decide', id, allow: true })}>
          Allow
        </Btn>
        <Btn onClick={() => api.send({ do: 'decide', id, allow: false })}>Reject</Btn>
      </div>
    </div>
  )
}

/** The screen for this state while the first phone is set up, with its name. `null` leaves it to the usual messages. */
export function useOnboarding(s: State, on: boolean, manual: ReactNode, leave: () => void): [string, ReactNode] | null {
  const [skipped, setSkipped] = useState(false),
    [passed, setPassed] = useState(false),
    [again, setAgain] = useState(false),
    [byHand, setByHand] = useState(false)
  const first = s.phase === 'firstRun',
    away = s.prefer === 'tailscale',
    all = guide(s, skipped)
  useEffect(() => {
    if (first) (setSkipped(false), setPassed(false), setByHand(false))
  }, [first])
  useEffect(() => {
    if (!s.steps?.opened) setAgain(false)
  }, [s.steps?.opened])
  // Once everything was there, a phone that naps does not bring the guide back. The ticks stay a moment before the code.
  const missing = s.phase === 'waiting' && away && !(s.code && all[0] && all[2] && (all[1] || passed)),
    [lingers, setLingers] = useState(false)
  useEffect(() => {
    if (missing) return setLingers(true)
    if (s.phase === 'waiting' && s.code) setPassed(true)
    const t = setTimeout(() => setLingers(false), 1500)
    return () => clearTimeout(t)
  }, [missing])
  if (!on) return null
  if (first) return ['hello', <Doors s={s} leave={leave} />]
  if (s.phase === 'approval' && s.approval) return ['number', <Digits s={s} />]
  const parts = away ? 2 : 3
  if (s.phase === 'connecting') return ['wait', <Wait at={parts - 1} of={parts} />]
  if (s.phase !== 'waiting' || s.firewallBlocks) return null
  if (away) {
    if (missing || lingers)
      return [
        'guide',
        <Guide
          s={s}
          skipped={skipped}
          skip={() => setSkipped(true)}
          foot={
            <button className="quiet" onClick={startOver}>
              Back
            </button>
          }
        />,
      ]
    return ['code', <Scan s={s} qr={s.code!.qr} />]
  }
  if (s.steps) {
    if (byHand) return ['by-hand', manual]
    if (!s.steps.opened || again) return ['code', <Scan s={s} qr={s.steps.qr} />]
    return [
      'wait',
      <Wait at={0} of={parts}>
        <Btn onClick={() => setAgain(true)}>Show the code</Btn>
        <Btn onClick={() => setByHand(true)}>Do it by hand</Btn>
      </Wait>,
    ]
  }
  return s.code && ['code', <Scan s={s} qr={s.code.qr} />]
}

/** The first picture opens out of the last tile. Then one offer at a time lies on it. */
export function FirstPicture({ s, bottom, done }: { s: State; bottom: number; done(): void }) {
  const hole = useRef<HTMLDivElement>(null)
  useLayoutEffect(() => {
    const n = hole.current!,
      from = last
    last = null
    if (!from || calm()) return
    const to = n.getBoundingClientRect()
    n.animate(
      [
        {
          left: from.x - to.x + 'px',
          top: from.y - to.y + 'px',
          width: from.w + 'px',
          height: from.h + 'px',
          borderRadius: '24px',
        },
        { left: 0, top: 0, width: to.width + 'px', height: to.height + 'px', borderRadius: '10px' },
      ],
      { duration: 720, easing: curve('--drawer') },
    )
  }, [])
  const w = s.webcam,
    later = (
      <Btn main={w.status === 'ready' && w.inUse} onClick={done}>
        {w.status === 'ready' ? 'Done' : 'Later'}
      </Btn>
    )
  const [key, title, text] =
    w.status !== 'ready'
      ? [
          'offer',
          'Use it in Zoom and Discord?',
          w.problem ?? (s.linux ? 'Asks for your password once.' : 'Windows asks for permission once.'),
        ]
      : w.inUse
        ? ['used', `${w.name} is in your call`, 'It reconnects by itself next time.']
        : ['ready', `Choose ${w.name} in your app`, 'It is in the list of cameras now.']
  return (
    <>
      {/* The video is a native layer under the page, so the page opens a hole above it. */}
      <div className="hole" ref={hole} />
      <div className="offer" role="status" style={{ bottom: bottom + 20 }}>
        <div key={key}>
          {key === 'used' ? (
            <span className="seal">
              <Tick />
            </span>
          ) : (
            <Icon name="Webcam" />
          )}
          <span className={w.problem && key === 'offer' ? 'bad' : ''}>
            <b>{title}</b>
            <small>{text}</small>
          </span>
          {later}
          {w.status !== 'ready' && (
            <button
              className="soft main"
              disabled={w.status === 'working'}
              onClick={() => api.send({ do: 'webcamSetUp' })}
            >
              {w.status === 'working' ? 'Setting up…' : w.status === 'outdated' ? 'Update webcam' : 'Set up webcam'}
            </button>
          )}
        </div>
      </div>
    </>
  )
}
