import { useEffect, useState, type ReactNode } from 'react'
import { api, type State, type Via } from './api'
import { Btn, Icon, Qr, usePhoneKind, type IconName } from './controls'
import { Guide } from './onboarding'

const Ask = ({
  icon,
  title,
  children,
  buttons,
}: {
  icon?: IconName
  title: string
  children?: ReactNode
  buttons?: ReactNode
}) => (
  <div>
    {icon ? <Icon name={icon} big /> : <div className="spin" />}
    <h2>{title}</h2>
    {children}
    {buttons && <div className="btns">{buttons}</div>}
  </div>
)

/** An address to type or copy. The button itself says when it worked. */
export function Address({ url, say }: { url: string; say(t: string): void }) {
  const [done, setDone] = useState(false),
    cut = url.indexOf('://') + 3
  useEffect(() => {
    if (!done) return
    const t = setTimeout(() => setDone(false), 1800)
    return () => clearTimeout(t)
  }, [done])
  const copy = () =>
    navigator.clipboard.writeText(url).then(
      () => setDone(true),
      () => say('Copy failed. Select the address instead.'),
    )
  return (
    <div className="url">
      <code title={url}>
        <i>{url.slice(0, cut)}</i>
        {url.slice(cut)}
      </code>
      <button
        className={'soft swap' + (done ? ' done' : '')}
        aria-label={done ? 'Address copied' : 'Copy address'}
        onClick={copy}
      >
        <span>
          <Icon name="Copy" />
          Copy
        </span>
        <span>
          <Icon name="Check" />
          Copied
        </span>
      </button>
    </div>
  )
}
const use = (via: Via) => () => api.send({ do: 'use', via })

function Waiting({ s, say }: { s: State; say(t: string): void }) {
  const other: Via = s.prefer === 'tailscale' ? 'local' : 'tailscale',
    ready = other === 'tailscale' ? s.useTailscale : s.useLocal
  const swap = (
    <Btn onClick={() => api.send(ready ? { do: 'showCode', via: other } : { do: 'use', via: other })}>
      {other === 'tailscale' ? 'Use Tailscale' : 'Use home network'}
    </Btn>
  )
  const [skipped, setSkipped] = useState(false)
  const back = s.canCloseCode && <Btn onClick={() => api.send({ do: 'hideCode' })}>Back to video</Btn>
  if (!s.code) {
    if (s.prefer === 'tailscale')
      return (
        <Guide
          s={s}
          skipped={skipped}
          skip={() => setSkipped(true)}
          foot={
            <div className="btns">
              {swap}
              {back}
            </div>
          }
        />
      )
    return (
      <Ask
        icon="Home"
        title="This PC isn't on a home network"
        buttons={
          <>
            {swap}
            {back}
          </>
        }
      >
        <p>Connect to Wi-Fi or a cable. Guest networks don't work.</p>
      </Ask>
    )
  }
  const { url, qr } = s.code
  return (
    <div className="pair">
      <Qr svg={qr} label="Pairing QR code" />
      <div>
        <h2>Scan with your phone</h2>
        <p>Point the Camera app at the code.</p>
        <Address url={url} say={say} />
        <p className="note">
          {s.code.via === 'tailscale' ? 'Turn on Tailscale on the phone too.' : 'Use the same network on both.'}
          {!!s.devices.length && ' Known phones need no code.'}
        </p>
        <div className="btns">
          {swap}
          {back}
        </div>
      </div>
    </div>
  )
}

/** One code for everything. The phone's page explains the certificate and then pairs. */
function OneCode({ s }: { s: State }) {
  const [byHand, setByHand] = useState(false)
  if (byHand) return <Steps s={s} />
  return (
    <div className="pair">
      <Qr svg={s.steps!.qr} label="Pairing QR code" />
      <div>
        <h2>{s.steps!.opened ? 'Continue on your phone' : 'Scan with your phone'}</h2>
        <p>It shows you how to trust this PC, then connects.</p>
        <div className="btns">
          <Btn onClick={() => setByHand(true)}>Do it by hand</Btn>
          {!!s.devices.length && <Btn onClick={() => api.send({ do: 'hideCode' })}>Close</Btn>}
        </div>
      </div>
    </div>
  )
}
/** The same in two codes: this one, and after Done the one for pairing. */
export function Steps({ s }: { s: State }) {
  const [android, kinds] = usePhoneKind()
  return (
    <div className="pair">
      <Qr svg={s.steps!.byHand} label="Certificate QR code" />
      <div>
        <h2>Trust this PC once</h2>
        {kinds}
        {android ? (
          <ol className="steps">
            <li>
              <span>Scan and download the file</span>
            </li>
            <li>
              <small>Search in Settings for</small>
              <span>
                <b>CA certificate</b> › Install anyway
              </span>
            </li>
            <li>
              <small>In Downloads</small>
              <span>
                Choose <b>local-ca.cer</b>
              </span>
            </li>
          </ol>
        ) : (
          <ol className="steps">
            <li>
              <span>
                Scan and tap <b>Allow</b>
              </span>
            </li>
            <li>
              <small>Settings</small>
              <span>
                <b>Profile Downloaded</b> › Install
              </span>
            </li>
            <li>
              <small>Settings › General › About</small>
              <span>
                <b>Certificate Trust Settings</b> › turn on <b>{s.steps!.name}</b>
              </span>
            </li>
          </ol>
        )}
        {android && <p className="note">For Chrome and Samsung Internet. Firefox needs one more step.</p>}
        <p className="note">Made on this PC, for private networks only.</p>
        <div className="btns">
          <Btn main onClick={() => api.send({ do: 'certificateSteps', open: false })}>
            Done
          </Btn>
          {!s.useTailscale && <Btn onClick={use('tailscale')}>Use Tailscale instead</Btn>}
        </div>
      </div>
    </div>
  )
}

export function message(s: State, say: (t: string) => void): ReactNode {
  const code = <Btn onClick={() => api.send({ do: 'showCode' })}>Pair again</Btn>
  switch (s.phase) {
    case 'waiting':
      if (s.firewallBlocks)
        return (
          <Ask
            icon="Locked"
            title={s.linux ? 'The firewall may block your phone' : 'Windows is blocking your phone'}
            buttons={
              <Btn main onClick={() => api.send({ do: 'firewallAllow' })}>
                Allow phones
              </Btn>
            }
          >
            {!s.linux && <p>This happens when the network question is dismissed.</p>}
            <p className="note">
              Opens {s.app} to your own network and Tailscale only.{' '}
              {s.linux ? 'Asks for your password' : 'Windows asks for permission'} once.
            </p>
          </Ask>
        )
      return s.steps ? <OneCode s={s} /> : <Waiting s={s} say={say} />
    case 'approval': {
      const a = s.approval
      return (
        a && (
          <Ask
            icon="Phones"
            title={`Allow this ${a.name === 'Phone' ? 'phone' : a.name}?`}
            buttons={
              <>
                <Btn main onClick={() => api.send({ do: 'decide', id: a.id, allow: true })}>
                  Allow
                </Btn>
                <Btn onClick={() => api.send({ do: 'decide', id: a.id, allow: false })}>Reject</Btn>
              </>
            }
          >
            <p>Check that the phone shows the same number.</p>
            <div className="digits" role="group" aria-label={a.digits}>
              {[...a.digits].map((d, i) => (
                <b key={i}>{d}</b>
              ))}
            </div>
            <p className="note">You only do this once.</p>
          </Ask>
        )
      )
    }
    case 'connecting':
      return (
        <div>
          <div className="spin" />
          <h2>{s.camera ? 'Connecting to your phone' : 'Tap Start camera on your phone'}</h2>
          <div className="btns">
            <Btn onClick={() => api.send({ do: 'showCode' })}>Show the code</Btn>
          </div>
        </div>
      )
    case 'reconnecting':
      return (
        <Ask title="Connection lost. Reconnecting…" buttons={code}>
          <p>The picture returns by itself.</p>
        </Ask>
      )
    case 'background':
      return (
        <Ask icon="Locked" title={`Open ${s.app} on your phone`} buttons={code}>
          <p>The camera pauses while the phone is locked or shows another app.</p>
        </Ask>
      )
    case 'stopped':
      return (
        <Ask icon="Video" title="Camera stopped on the phone" buttons={code}>
          <p>Tap Start camera on the phone to continue.</p>
        </Ask>
      )
    case 'denied':
      return (
        <Ask icon="Camera" title="The phone blocked the camera">
          <p>
            In Safari, open the page menu › Website Settings › Camera › <b>Allow</b>. On Android, the phone shows where.
            Then tap Try again.
          </p>
        </Ask>
      )
    case 'cameraFailed':
      if (s.camera?.detail === 'NoH264')
        return (
          <Ask icon="Warning" title="The phone's browser can't send the video" buttons={code}>
            <p>It has no H.264 encoder. Pair again with another browser on the phone, such as Chrome.</p>
          </Ask>
        )
      return (
        <Ask icon="Warning" title="The phone's camera didn't start">
          <p>Close other camera apps on the phone, then tap Try again there.</p>
          {s.camera?.detail && <p className="note">The phone says: {s.camera.detail}</p>}
        </Ask>
      )
    case 'error':
      return (
        <Ask
          icon="Warning"
          title={`${s.app} can't start its phone connection`}
          buttons={
            <>
              <Btn main onClick={() => api.send({ do: 'retry' })}>
                Try again
              </Btn>
              {!s.devices.length && <Btn onClick={() => api.send({ do: 'startOver' })}>Connect another way</Btn>}
            </>
          }
        >
          <p>{s.problem}</p>
        </Ask>
      )
    default:
      return null
  }
}
