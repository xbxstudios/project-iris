import { useEffect, useRef, useState, type ReactNode } from 'react'
import { api, type State } from './api'
import { lasts } from './capture'
import { Icon, type IconName } from './controls'
import icon from './icon.png'
import { Address } from './messages'

const Row = ({ title, note, children }: { title: string; note?: ReactNode; children?: ReactNode }) => (
  <div className="set-row">
    <div>
      {title}
      {note && <small>{note}</small>}
    </div>
    {children}
  </div>
)
const Toggle = ({
  title,
  note,
  on,
  off,
  onChange,
}: {
  title: string
  note?: string
  on: boolean
  off?: string | false
  onChange(v: boolean): void
}) => (
  <button
    className="set-row sw"
    role="switch"
    aria-checked={on}
    disabled={!!off}
    title={off || undefined}
    onClick={() => onChange(!on)}
  >
    <div>
      {title}
      {note && <small>{note}</small>}
    </div>
    <i />
  </button>
)

function General({ s, say, go }: { s: State; say(t: string): void; go(tab: 'Webcam'): void }) {
  const w = s.webcam
  return (
    <>
      <div className="card">
        <Toggle
          title={`Start ${s.app} ${s.linux ? 'when you sign in' : 'with Windows'}`}
          note={s.tray ? 'Quietly, in the tray' : undefined}
          on={s.startsWithWindows}
          onChange={on => api.send({ do: 'startWithWindows', on })}
        />
        {s.tray && (
          <Toggle
            title="Keep running when closed"
            note="Quit from the tray icon"
            on={s.keepsRunning}
            onChange={on => api.send({ do: 'keepRunning', on })}
          />
        )}
        <Row
          title="Webcam for other apps"
          note={{ missing: 'Not set up', outdated: 'Needs an update', working: 'Working…', ready: 'Ready' }[w.status]}
        >
          <button className="soft" onClick={() => go('Webcam')}>
            Open
          </button>
        </Row>
        <Row title="App data" note="Settings, phones and certificates">
          <button className="soft" onClick={() => api.send({ do: 'open', what: 'data' })}>
            Show folder
          </button>
        </Row>
        <Row title="Log" note="Errors, for bug reports">
          <button className="soft" onClick={() => api.send({ do: 'open', what: 'log' })}>
            Show
          </button>
        </Row>
      </div>
      <div className="card">
        <Toggle
          title="OBS feed"
          note={s.feedWatched ? 'In use' : 'For a Browser Source on this PC'}
          on={!!s.feed}
          onChange={on => api.send({ do: 'feed', on })}
        />
        {s.feed && (
          <div className="feed">
            <Address url={s.feed} say={say} />
          </div>
        )}
      </div>
    </>
  )
}
function Connection({ s, close }: { s: State; close(): void }) {
  const only = 'One of them has to stay on'
  return (
    <>
      <div className="card">
        <Toggle
          title="Tailscale"
          note="Home and away. The PC’s name is public in certificate logs."
          on={s.useTailscale}
          off={s.useTailscale && !s.useLocal && only}
          onChange={on => api.send({ do: 'connection', via: 'tailscale', on })}
        />
        <Toggle
          title="Home network"
          note="Needs a certificate on the iPhone"
          on={s.useLocal}
          off={s.useLocal && !s.useTailscale && only}
          onChange={on => api.send({ do: 'connection', via: 'local', on })}
        />
        {s.useLocal && (
          <Row title="iPhone certificate" note="For a new phone">
            <button
              className="soft"
              onClick={() => {
                api.send({ do: 'certificateSteps', open: true })
                close()
              }}
            >
              Show steps
            </button>
          </Row>
        )}
      </div>
      <div className="card">
        <Row
          title={s.linux ? 'Firewall' : 'Windows Firewall'}
          note={
            <>
              <i className={'dot ' + (s.firewallBlocks ? 'bad' : 'ok still')} />
              {s.firewallBlocks ? (s.linux ? 'May block your phone' : 'Blocks your phone') : 'Not blocking'}
            </>
          }
        >
          {s.firewallBlocks && (
            <button className="soft main" onClick={() => api.send({ do: 'firewallAllow' })}>
              Allow phones
            </button>
          )}
        </Row>
      </div>
    </>
  )
}
function Recording({ s }: { s: State }) {
  const c = s.capture
  return (
    <div className="card">
      <Row
        title="Save to"
        note={
          <span className="path" title={c.folder}>
            {c.folder}
          </span>
        }
      >
        <button
          className="soft"
          disabled={c.recording !== 'off'}
          title={c.recording !== 'off' ? 'Stop the recording first' : undefined}
          onClick={() => api.send({ do: 'chooseFolder' })}
        >
          Change
        </button>
      </Row>
      <Row title="Recordings and snapshots">
        <button className="soft" onClick={() => api.send({ do: 'showCaptures' })}>
          Show
        </button>
      </Row>
      {c.room != null && (
        <Row
          title="Space for recording"
          note={
            c.low ? (
              <>
                <i className="dot warn" />
                Almost full
              </>
            ) : undefined
          }
        >
          <span className="dim">{lasts(c.room)}</span>
        </Row>
      )}
      <Row title="Sound" note="Not recorded. Use OBS if you need it." />
    </div>
  )
}
const KEYS: [string, string[]][] = [
  ['Record, stop', ['R']],
  ['Snapshot', ['S']],
  ['Use preset 1 to 9', ['Alt', '1 – 9']],
  ['Close a panel', ['Esc']],
  ['Zoom', ['Mouse wheel']],
  ['Bigger slider steps', ['Shift', 'Arrows']],
  ['Reset a slider', ['Backspace']],
]
const Shortcuts = () => (
  <div className="card">
    {KEYS.map(([t, k]) => (
      <Row key={t} title={t}>
        <span className="keys">
          {k.map(x => (
            <kbd key={x}>{x}</kbd>
          ))}
        </span>
      </Row>
    ))}
  </div>
)

const CREDITS: [string, string][] = [
  ['Nucleo', 'Icons'],
  ['Emil Kowalski', 'Design and motion guides'],
  ['Tauri', 'App window'],
  ['str0m', 'Video connection'],
  ['rustls, axum', 'Secure phone page'],
  ['React', 'Interface'],
]
function About({ s }: { s: State }) {
  const u = s.update,
    busy = u.is === 'checking' || u.is === 'downloading' || u.is === 'installing'
  const text =
    u.is === 'failed'
      ? {
          offline: 'GitHub can’t be reached',
          noRelease: 'No release to update from yet',
          signature: 'The download wasn’t genuine, so it was deleted',
          other: 'The update didn’t work',
        }[u.problem]
      : u.is === 'downloading'
        ? `Downloading ${u.version}${u.percent == null ? '…' : ` · ${u.percent}%`}`
        : u.is === 'ready'
          ? `${u.version} is ready${s.connected ? '. The camera stops for a moment.' : ''}`
          : u.is === 'installing'
            ? `Installing ${u.version}…`
            : {
                off: s.linux ? 'Not on Linux yet' : 'Only in the installed app',
                idle: 'Not checked yet',
                checking: 'Checking…',
                latest: 'You have the newest version',
              }[u.is]
  return (
    <>
      <div className="about">
        <img className="logo" src={icon} alt="" />
        <div>
          <b>{s.app}</b>
          <small>Version {s.version}</small>
        </div>
      </div>
      <div className="card">
        <Row title="Updates" note={<span role="status">{text}</span>}>
          {u.is === 'ready' ? (
            <button className="soft main" onClick={() => api.send({ do: 'updateInstall' })}>
              Restart to update
            </button>
          ) : (
            u.is !== 'off' && (
              <button className="soft" disabled={busy} onClick={() => api.send({ do: 'updateCheck' })}>
                Check
              </button>
            )
          )}
        </Row>
        {u.is === 'downloading' && (
          <div className="load" role="progressbar" aria-label="Download" aria-valuenow={u.percent ?? undefined}>
            <i style={{ transform: `scaleX(${(u.percent ?? 0) / 100})` }} />
          </div>
        )}
        {u.is !== 'off' && (
          <Toggle
            title="Download updates by itself"
            note="Installs only when you say so"
            on={s.updatesItself}
            onChange={on => api.send({ do: 'updateByItself', on })}
          />
        )}
        <Row title="What’s new">
          <button className="soft" onClick={() => api.send({ do: 'open', what: 'releases' })}>
            Releases
          </button>
        </Row>
        <Row title="Source code">
          <button className="soft" onClick={() => api.send({ do: 'open', what: 'source' })}>
            GitHub
          </button>
        </Row>
      </div>
      <h3>Built with</h3>
      <dl className="card credits">
        {CREDITS.map(([n, t]) => (
          <div key={n}>
            <dt>{n}</dt>
            <dd>{t}</dd>
          </div>
        ))}
      </dl>
    </>
  )
}

const PAGES = ['General', 'Recording', 'Connection', 'Shortcuts', 'About'] as const,
  MARK: Record<(typeof PAGES)[number], IconName> = {
    General: 'Settings',
    Recording: 'Video',
    Connection: 'Phones',
    Shortcuts: 'Keys',
    About: 'Info',
  }
export function Settings({
  s,
  say,
  open,
  onClose,
  go,
}: {
  s: State
  say(t: string): void
  open: boolean
  onClose(): void
  go(tab: 'Webcam'): void
}) {
  const ref = useRef<HTMLDialogElement>(null),
    [page, setPage] = useState<(typeof PAGES)[number]>('General')
  // A waiting update is the reason for the mark on the button, so the button leads to it.
  useEffect(() => {
    if (open && s.update.is === 'ready') setPage('About')
  }, [open])
  useEffect(() => {
    const d = ref.current!
    if (open && !d.open) {
      d.showModal()
      requestAnimationFrame(() => d.querySelector<HTMLElement>('[aria-current]')?.focus())
    } else if (!open && d.open) d.close()
  }, [open])
  return (
    <dialog
      ref={ref}
      className="settings"
      aria-label="Settings"
      onClose={onClose}
      onPointerDown={e => {
        if (e.target === e.currentTarget) onClose()
      }}
    >
      <div className="frame">
        <nav aria-label="Settings">
          {PAGES.map(p => (
            <button key={p} aria-current={p === page ? 'page' : undefined} onClick={() => setPage(p)}>
              <Icon name={MARK[p]} />
              <span>{p}</span>
            </button>
          ))}
        </nav>
        <section>
          <header>
            <h2>{page}</h2>
            <button className="shut" aria-label="Close settings" onClick={onClose}>
              <svg viewBox="0 0 10 10">
                <path d="M0 0l10 10M10 0L0 10" />
              </svg>
            </button>
          </header>
          <div className="page" key={page}>
            {page === 'General' ? (
              <General s={s} say={say} go={go} />
            ) : page === 'Recording' ? (
              <Recording s={s} />
            ) : page === 'Connection' ? (
              <Connection s={s} close={onClose} />
            ) : page === 'Shortcuts' ? (
              <Shortcuts />
            ) : (
              <About s={s} />
            )}
          </div>
        </section>
      </div>
    </dialog>
  )
}
