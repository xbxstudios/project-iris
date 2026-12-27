/* What the user sees before and after the live picture, and small helpers for the rest of the page. */

/** The elements of index.html that the script uses. */
interface Elements {
  close: HTMLButtonElement
  digits: HTMLElement
  dot: HTMLElement
  flip: HTMLButtonElement
  go: HTMLButtonElement
  hint: HTMLElement
  lens: HTMLButtonElement
  lenses: HTMLElement
  mark: HTMLElement
  more: HTMLButtonElement
  shade: HTMLElement
  sheet: HTMLElement
  status: HTMLElement
  steps: HTMLElement
  stop: HTMLButtonElement
  text: HTMLElement
  title: HTMLElement
  torch: HTMLButtonElement
  video: HTMLVideoElement
  way: HTMLElement
  words: HTMLElement
  zooms: HTMLElement
}
export const $ = <K extends keyof Elements>(id: K) => document.getElementById(id) as Elements[K]
export const wait = (ms: number) => new Promise<void>(r => setTimeout(r, ms))
export const reload = () => location.reload()

/** Safari on an iPhone or iPad. iPads call themselves a Mac, but only Safari there knows about Home Screen apps. */
export const apple = 'standalone' in navigator
export const android = /Android/.test(navigator.userAgent)
/** What the phone is called in the texts on its own screen. */
export const device = /iPhone|iPad/.exec(navigator.userAgent)?.[0] ?? 'phone'

/** Where the page belongs, for the texts. */
export const browser = android ? 'Chrome' : device === 'phone' ? 'your browser' : 'Safari'
/** Some browsers inside other apps have no camera at all. */
export const hasCamera = !!navigator.mediaDevices?.getUserMedia && 'RTCPeerConnection' in window

/** Home Screen app. */
export const standalone = navigator.standalone === true || matchMedia('(display-mode: standalone)').matches
/** Opened inside another app, such as a code scanner. Apple's own scanner can't be told from Safari. */
export const inApp =
  !standalone && (/; wv\)/.test(navigator.userAgent) || (device !== 'phone' && !/ Safari\//.test(navigator.userAgent)))

const calm = matchMedia('(prefers-reduced-motion:reduce)')
export const dot = (color: '' | 'ok' | 'warn', text: string) => {
  $('dot').className = color
  $('status').textContent = text
}
export function card(title: string, text: string, button?: string, act: (() => void) | null = null) {
  // A new message arrives instead of being swapped in place. Less movement: only fades.
  if ($('title').textContent !== title)
    $('words').animate(
      [
        { opacity: 0, transform: calm.matches ? 'none' : 'translateY(8px)' },
        { opacity: 1, transform: 'none' },
      ],
      { duration: 260, easing: 'cubic-bezier(.23,1,.32,1)' },
    )
  document.body.dataset.view = 'start'
  $('digits').hidden = true
  $('mark').hidden = false
  $('title').textContent = title
  $('text').textContent = text
  $('go').hidden = !button
  $('go').disabled = false
  $('go').textContent = button || ''
  $('go').onclick = act
  $('steps').hidden = $('more').hidden = true
}
export const more = (text: string, act: () => void) => {
  $('more').hidden = false
  $('more').textContent = text
  $('more').onclick = act
}
/** How far the first connection is. The last step is the camera; at home, trusting the PC came first. */
export function way(at: number, guided: boolean) {
  const n = guided ? 3 : 2,
    now = n - 2 + at
  $('way').hidden = false
  $('way').setAttribute('aria-label', `Step ${now + 1} of ${n}`)
  while ($('way').children.length < n) $('way').append(document.createElement('i'))
  ;[...$('way').children].forEach((x, i) => (x.className = i < now ? 'done' : i === now ? 'now' : ''))
}

/** Rebuilds the content only when `key` says that it is different. */
export function keep(box: HTMLElement, key: string, make: () => Node[]) {
  if (box.dataset.key !== key) {
    box.dataset.key = key
    box.replaceChildren(...make())
  }
}
export function radio(act: () => void, inside: Node[], name?: string) {
  const b = document.createElement('button')
  b.setAttribute('role', 'radio')
  b.setAttribute('aria-checked', 'false')
  if (name) b.setAttribute('aria-label', name)
  b.append(...inside)
  b.onclick = act
  return b
}
