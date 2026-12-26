import { useEffect, useState, type ReactNode } from 'react'
import { api, type State, type Via } from './api'
import { Icon, type IconName } from './controls'

const Ask = ({ icon, title, children, buttons }: { icon?: IconName; title: string; children?: ReactNode; buttons?: ReactNode }) => <div>{icon ? <Icon name={icon} big /> : <div className="spin" />}<h2>{title}</h2>{children}{buttons && <div className="btns">{buttons}</div>}</div>
const Btn = ({ main, onClick, children }: { main?: boolean; onClick(): void; children: ReactNode }) => <button className={'soft' + (main ? ' main' : '')} onClick={onClick}>{children}</button>
const Qr = ({ svg, label }: { svg: string; label: string }) => <div className="qr" role="img" aria-label={label} dangerouslySetInnerHTML={{ __html: svg }} />

/** The address for a phone that can't scan. The button itself says when it worked. */
function Address({ url, say }: { url: string; say(t: string): void }) {
  const [done, setDone] = useState(false), cut = url.indexOf('://') + 3
  useEffect(() => { if (!done) return; const t = setTimeout(() => setDone(false), 1800); return () => clearTimeout(t) }, [done])
  const copy = () => navigator.clipboard.writeText(url).then(() => setDone(true), () => say('Copy failed. Select the address instead.'))
  return <div className="url"><code title={url}><i>{url.slice(0, cut)}</i>{url.slice(cut)}</code>
    <button className={'soft swap' + (done ? ' done' : '')} aria-label={done ? 'Address copied' : 'Copy address'} onClick={copy}><span><Icon name="Copy" />Copy</span><span><Icon name="Check" />Copied</span></button></div>
}
const use = (via: Via) => () => api.send({ do: 'use', via })

const TAILSCALE: Record<string, [string, string]> = {
  notInstalled: ['Install Tailscale on this PC', 'Get it from tailscale.com on this PC and on your iPhone, and sign in to the same account on both.'],
  signedOut: ['Sign in to Tailscale', 'Open Tailscale on this PC and sign in. Use the same account on your iPhone.'],
  stopped: ['Turn Tailscale on', 'Tailscale is installed but not connected. Open it on this PC and connect.'],
  noHttps: ['Turn on HTTPS in Tailscale', 'In the Tailscale admin console, open DNS and turn on MagicDNS and HTTPS Certificates. This PC’s name then appears in public certificate logs.'],
}

function Waiting({ s, say }: { s: State; say(t: string): void }) {
  const other: Via = s.prefer === 'tailscale' ? 'local' : 'tailscale', ready = other === 'tailscale' ? s.useTailscale : s.useLocal
  const swap = <Btn onClick={() => api.send(ready ? { do: 'showCode', via: other } : { do: 'use', via: other })}>{other === 'tailscale' ? 'Use Tailscale' : 'Use home network'}</Btn>
  const back = s.canCloseCode && <Btn onClick={() => api.send({ do: 'hideCode' })}>Back to video</Btn>
  if (!s.code) {
    if (s.prefer === 'tailscale') {
      const t = TAILSCALE[s.tailscale?.state ?? '']
      return t ? <Ask icon="Tailscale" title={t[0]} buttons={<>{swap}{back}</>}><p>{t[1]}</p><p className="note">{s.app} checks every few seconds and continues on its own.</p></Ask>
        : <div><div className="spin" /><h2>Getting the certificate</h2><p>The first time can take a minute.</p></div>
    }
    return <Ask icon="Home" title="This PC isn't on a home network" buttons={<>{swap}{back}</>}><p>Connect to Wi-Fi or a network cable. A public or guest network won't work.</p></Ask>
  }
  const { url, qr } = s.code
  return <div className="pair"><Qr svg={qr} label="Pairing QR code" />
    <div><h2>Scan with your iPhone</h2><p>Point the Camera app at the code. It works once.</p>
      <Address url={url} say={say} />
      <p className="note">{s.code.via === 'tailscale' ? 'Tailscale has to be on, on the phone too.' : 'The phone has to be on the same network.'}{!!s.devices.length && ' Approved phones connect when you open the page in Safari again.'}</p>
      <div className="btns">{swap}{back}</div></div></div>
}

const Steps = ({ s }: { s: State }) => <div className="pair"><Qr svg={s.steps!.qr} label="Certificate QR code" />
  <div><h2>Trust this PC once</h2>
    <ol><li>Scan the code and allow the download.</li><li>Open Settings, tap <b>Profile Downloaded</b>, then Install.</li><li>Go to General, About, <b>Certificate Trust Settings</b> and turn on <b>{s.steps!.name}</b>.</li></ol>
    <p className="note">The certificate was made on this PC and only works for private network addresses.</p>
    <div className="btns"><Btn main onClick={() => api.send({ do: 'certificateSteps', open: false })}>Done</Btn>{!s.useTailscale && <Btn onClick={use('tailscale')}>Use Tailscale instead</Btn>}</div></div></div>

export function message(s: State, say: (t: string) => void): ReactNode {
  const code = <Btn onClick={() => api.send({ do: 'showCode' })}>Pair again</Btn>
  switch (s.phase) {
    case 'firstRun': return <Ask icon="Phones" title="How will your iPhone connect?"><p>Both options are secure. You can add the other one later.</p><div className="picks">
      <button className="soft pick" onClick={use('tailscale')}><Icon name="Tailscale" /><span>Tailscale<small>Works at home and away, with no certificate to install. This PC’s name will appear in public certificate logs.</small></span></button>
      <button className="soft pick" onClick={use('local')}><Icon name="Home" /><span>Home network only<small>Works without an account. You install and trust a certificate on the iPhone once.</small></span></button></div></Ask>
    case 'waiting': return s.steps ? <Steps s={s} /> : <Waiting s={s} say={say} />
    case 'approval': { const a = s.approval; return a && <Ask icon="Phones" title={`Allow this ${a.name === 'Phone' ? 'phone' : a.name}?`} buttons={<><Btn main onClick={() => api.send({ do: 'decide', id: a.id, allow: true })}>Allow</Btn><Btn onClick={() => api.send({ do: 'decide', id: a.id, allow: false })}>Reject</Btn></>}>
      <p>Check that the phone shows the same number.</p><div className="digits" role="group" aria-label={a.digits}>{[...a.digits].map((d, i) => <b key={i}>{d}</b>)}</div><p className="note">You only do this once.</p></Ask> }
    case 'connecting': return <div><div className="spin" /><h2>{s.camera ? 'Connecting to your phone' : 'Tap Start camera on your phone'}</h2><div className="btns"><Btn onClick={() => api.send({ do: 'showCode' })}>Show the code</Btn></div></div>
    case 'reconnecting': return <Ask title="Connection lost. Reconnecting…" buttons={code}><p>The picture returns on its own when the phone is back.</p></Ask>
    case 'background': return <Ask icon="Locked" title={`Open ${s.app} on your iPhone`} buttons={code}><p>iOS stops the camera when Safari is in the background or the phone is locked. The picture returns when you open Safari again.</p></Ask>
    case 'stopped': return <Ask icon="Video" title="Camera stopped on the phone" buttons={code}><p>Tap Start camera on the phone to continue.</p></Ask>
    case 'denied': return <Ask icon="Camera" title="Safari blocked the camera"><p>On the iPhone, open the page menu in the address bar, choose Website Settings, and set Camera to Allow. Then tap Try again.</p></Ask>
    case 'cameraFailed': return <Ask icon="Warning" title="The phone's camera didn't start"><p>Close other apps that use the camera, then tap Try again on the phone.</p>{s.camera?.detail && <p className="note">Safari reported: {s.camera.detail}</p>}</Ask>
    case 'error': return <Ask icon="Warning" title={`${s.app} can't start its phone connection`} buttons={<Btn main onClick={() => api.send({ do: 'retry' })}>Try again</Btn>}><p>{s.problem}</p></Ask>
    default: return null
  }
}
