import { useEffect, useRef, useState } from 'react'
import { api, type CaptureChoice, type State } from './api'
import { lasts } from './capture'
import { Icon, Radios, Row, Sure, type IconName } from './controls'
import icon from './icon.png'
import { Address } from './messages'
import { Shortcuts, type ShortcutProps } from './shortcuts'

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

type Restart = { setUp(): void; reset(): void }
function StartAgain({ s, setUp, reset }: { s: State } & Restart) {
  const [ask, setAsk] = useState(false),
    off = s.capture.recording !== 'off',
    why = off ? 'Stop the recording first' : undefined
  return (
    <div className="card">
      <Row title="Setup" note="Everything saved stays">
        <button className="soft" disabled={off} title={why} onClick={setUp}>
          Start again
        </button>
      </Row>
      {ask ? (
        <div className="sure" role="group" aria-label={`Reset ${s.app}?`}>
          <span>
            Delete all phones, scenes, presets and settings?
            <small>This can’t be undone. Recordings and snapshots stay.</small>
          </span>
          <Sure yes={`Reset ${s.app}`} no="Cancel" onYes={() => !off && reset()} onNo={() => setAsk(false)} />
        </div>
      ) : (
        <Row title={`Reset ${s.app}`} note="Like the first start">
          <button className="soft" disabled={off} title={why} onClick={() => setAsk(true)}>
            Reset
          </button>
        </Row>
      )}
    </div>
  )
}
function General({
  s,
  say,
  go,
  restart,
}: {
  s: State
  say(t: string): void
  go(tab: 'Webcam'): void
  restart: Restart
}) {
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
        <Row title="App data" note="Folder with settings, phones and certificates">
          <button className="soft" onClick={() => api.send({ do: 'open', what: 'data' })}>
            Open
          </button>
        </Row>
        <Row title="Log" note="Errors, for bug reports">
          <button className="soft" onClick={() => api.send({ do: 'open', what: 'log' })}>
            Open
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
      <StartAgain s={s} {...restart} />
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
          note="Needs a certificate on the phone"
          on={s.useLocal}
          off={s.useLocal && !s.useTailscale && only}
          onChange={on => api.send({ do: 'connection', via: 'local', on })}
        />
        {s.useLocal && (
          <Row title="Phone certificate" note="Once for each new phone">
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
              {s.firewallBlocks ? (s.linux ? 'May block your phone' : 'Blocks your phone') : 'Lets your phone in'}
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
/** Rounded to what helps to compare: 47 MB, 370 MB, 1.2 GB. */
const bytes = (n: number) =>
  n < 1e8 ? `${Math.round(n / 1e6)} MB` : n < 1e9 ? `${Math.round(n / 1e7) * 10} MB` : `${(n / 1e9).toFixed(1)} GB`
function Recording({ s }: { s: State }) {
  const c = s.capture,
    off = c.recording !== 'off' ? 'Stop the recording first' : undefined,
    change = (x: Partial<CaptureChoice>) => api.send({ do: 'captureChoice', choice: { ...c.choice, ...x } }),
    quality = (value: CaptureChoice['quality'], name: string) => ({
      value,
      off,
      label: (
        <>
          {name}
          {c.minute && <small>{bytes(c.minute[value])}</small>}
        </>
      ),
    })
  return (
    <>
      <div className="card">
        <Row
          title="Save to"
          note={
            <span className="path" title={c.folder}>
              {c.folder}
            </span>
          }
        >
          <button className="soft" disabled={!!off} title={off} onClick={() => api.send({ do: 'chooseFolder' })}>
            Change
          </button>
        </Row>
        <Row title="Recordings and snapshots">
          <button className="soft" onClick={() => api.send({ do: 'showCaptures' })}>
            Open
          </button>
        </Row>
        {c.room != null && (
          <Row
            title="Space left"
            note={
              c.low ? (
                <>
                  <i className="dot warn" />
                  Almost full
                </>
              ) : undefined
            }
          >
            <span className="dim">
              {lasts(c.room)}
              {c.room >= 60 && ' of video'}
            </span>
          </Row>
        )}
      </div>
      <div className="card">
        <Row title="Quality" note={c.minute ? 'Space for a minute' : undefined}>
          <Radios
            kind="seg two"
            label="Quality"
            options={[quality('small', 'Small'), quality('standard', 'Standard'), quality('high', 'High')]}
            value={c.choice.quality}
            onChange={quality => change({ quality })}
          />
        </Row>
        <Row title="Size" note={c.size ? `Now ${c.size[0]} × ${c.size[1]}` : undefined}>
          <Radios<CaptureChoice['largest']>
            kind="seg"
            label="Size"
            options={[
              { value: 'full', label: 'Full', off },
              { value: 'p1080', label: '1080p', off },
              { value: 'p720', label: '720p', off },
            ]}
            value={c.choice.largest}
            onChange={largest => change({ largest })}
          />
        </Row>
        <Row title="Snapshots" note={c.choice.snapshots === 'png' ? 'Every detail' : 'Smaller files'}>
          <Radios<CaptureChoice['snapshots']>
            kind="seg"
            label="Snapshots"
            options={[
              { value: 'png', label: 'PNG', off },
              { value: 'jpeg', label: 'JPEG', off },
            ]}
            value={c.choice.snapshots}
            onChange={snapshots => change({ snapshots })}
          />
        </Row>
      </div>
      <p className="note">Recordings have no sound. Use OBS if you need it.</p>
    </>
  )
}
function About({ s }: { s: State }) {
  const u = s.update,
    busy = u.is === 'checking' || u.is === 'downloading' || u.is === 'installing',
    recording = s.capture.recording !== 'off'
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
          ? `${u.version} is ready${recording ? '. Stop the recording first.' : s.connected ? '. The camera stops for a moment.' : ''}`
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
          <small>
            Version {s.version}
            <span aria-hidden="true">·</span>
            <button onClick={() => api.send({ do: 'open', what: 'author' })}>by xbxstudios</button>
          </small>
        </div>
      </div>
      <div className="card">
        <Row title="Updates" note={<span role="status">{text}</span>}>
          {u.is === 'ready' ? (
            <button className="soft main" disabled={recording} onClick={() => api.send({ do: 'updateInstall' })}>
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
            title="Download updates automatically"
            note="You choose when to install"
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
        <Row title="Report a problem" note="The log helps. It is under General.">
          <button className="soft" onClick={() => api.send({ do: 'open', what: 'report' })}>
            Report
          </button>
        </Row>
        <Row title="Licenses" note="Of the libraries in it">
          <button className="soft" onClick={() => api.send({ do: 'open', what: 'licenses' })}>
            Open
          </button>
        </Row>
      </div>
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
  toast,
  open,
  onClose,
  go,
  keys,
  restart,
}: {
  s: State
  say(t: string): void
  toast: { t: string; on: boolean }
  open: boolean
  onClose(): void
  go(tab: 'Webcam'): void
  keys: ShortcutProps
  restart: Restart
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
              <General s={s} say={say} go={go} restart={restart} />
            ) : page === 'Recording' ? (
              <Recording s={s} />
            ) : page === 'Connection' ? (
              <Connection s={s} close={onClose} />
            ) : page === 'Shortcuts' ? (
              <Shortcuts {...keys} />
            ) : (
              <About s={s} />
            )}
          </div>
        </section>
        {/* The one over the picture is behind this dialog. */}
        <div className="said">
          <div className={'pill' + (toast.on ? ' on' : '')} role="status">
            {toast.t}
          </div>
        </div>
      </div>
    </dialog>
  )
}
