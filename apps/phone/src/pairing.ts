/* Pairing: the link asks, then the PC decides. Until then the same link also works in another browser. Home Screen apps start from a link of their own. */
import { $, android, browser, card, device, dot, hasCamera, inApp, more, standalone, wait, way } from './page'
import { PROTOCOL } from './protocol'
import { begin, ended } from './session'

/** Chrome and Samsung Internet tell the model when asked. Some makers put a part number there, which says nothing. */
async function model() {
  if (!android) return device === 'phone' ? 'Phone' : device
  const told = await navigator.userAgentData
    ?.getHighEntropyValues(['model'])
    .then(x => x.model)
    .catch(() => '')
  return told && /[a-z]/.test(told) ? told : 'Android phone'
}
const unreachable = () =>
  ended("Can't reach your PC", 'Check that the phone is on the same network, then try again.', 'Try again')

/** Pairing belongs to one browser. So a preview inside another app sends the user on before it asks the PC. */
export async function arrive(token: string) {
  if (!inApp && hasCamera) return pair(token).catch(unreachable)
  dot('', 'Not connected')
  card(`Open this in ${browser}`, `This is only a preview. The same link works in ${browser}.`)
  if (hasCamera) more('Continue here', () => pair(token).catch(unreachable))
}
async function pair(token: string) {
  const guided = location.hash === '#guided'
  way(0, guided)
  card('Connecting to your PC', 'One moment.')
  dot('warn', 'Pairing')
  const r = await fetch('/api/v1/pair', {
    method: 'POST',
    headers: { authorization: 'Pair ' + token, 'content-type': 'application/json' },
    body: JSON.stringify({ protocol: PROTOCOL, name: await model() }),
  })
  if (!r.ok) return ended('This code no longer works', 'Scan the new code on your PC. Each code pairs one phone.')
  const { digits }: { digits: string } = await r.json()
  card(
    'Allow this phone on your PC',
    'Check that your PC shows the same number, then choose Allow there.' +
      // The scanner in the Control Center looks like Safari to the page, but forgets the pairing.
      (device === 'phone' ? '' : ' If you see a Safari button, tap it first.'),
  )
  $('digits').replaceChildren(...[...digits].map(d => Object.assign(document.createElement('b'), { textContent: d })))
  $('digits').hidden = false
  $('mark').hidden = true
  for (;;) {
    let q
    try {
      q = await fetch('/api/v1/pair')
    } catch {
      await wait(1000)
      continue
    }
    if (q.status === 202) continue
    if (!q.ok)
      return ended(
        'Not connected here',
        'It was rejected, took too long, or went on in another browser.',
        'Try again', // The link may still work. If not, the server says what to do.
      )
    history.replaceState(null, '', '/') // keeps the used code out of bookmarks and history
    dot('ok', 'Paired')
    way(1, guided)
    return start(true)
  }
}

/** iOS gives a Home Screen app cookies of its own, so a remembered phone makes a link the app can start from. */
export function guide() {
  card('Add to Home Screen', 'It then opens full screen, like an app.')
  more('Not now', () => location.replace('/'))
  $('steps').hidden = false
  $('mark').hidden = true
}
export async function claim() {
  if (!standalone) return ended('Open this from the Home Screen', 'This link only starts the Home Screen app.')
  card('Connecting to your PC', 'One moment.')
  const r = await fetch('/api/v1/install', {
    method: 'POST',
    headers: { authorization: 'Pair ' + location.pathname.split('/')[2] },
  })
  if (!r.ok)
    return ended(
      'This icon no longer works',
      'Remove it from the Home Screen. Then open the page in Safari and add it again.',
    )
  ready()
}

/** The phone is paired. Goes on by itself if the camera is allowed already. */
export function ready() {
  start()
  if (standalone) navigator.serviceWorker?.register('/worker.js').catch(() => {})
  navigator.permissions
    ?.query({ name: 'camera' })
    .then(p => {
      if (p.state === 'granted') begin()
    })
    .catch(() => {})
}
function start(first = false) {
  card(
    first ? 'Last step: your camera' : `Use this ${device} as a camera`,
    `Your ${device} will ask for the camera. Video goes straight to your PC and nowhere else.`,
    'Start camera',
    begin,
  )
  if (!standalone && 'standalone' in navigator)
    more('Add to Home Screen', () => {
      location.href = '/install'
    })
}
