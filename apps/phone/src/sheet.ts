/* The sheet with the lenses. */
import { $ } from './page'

let opener: Element | null = null
const whole = () => $('sheet').classList.toggle('whole', $('sheet').scrollHeight <= $('sheet').clientHeight)
addEventListener('resize', whole)
export function sheet(open: boolean) {
  letGo()
  document.body.classList.toggle('sheet', open)
  whole()
  $('sheet').inert = !open
  if (open) {
    opener = document.activeElement
    $('close').focus({ preventScroll: true })
  } else if (opener instanceof HTMLElement) opener.focus({ preventScroll: true })
}
$('close').onclick = $('shade').onclick = () => sheet(false)
addEventListener('keydown', e => {
  if (e.key === 'Escape') sheet(false)
})

/* Swipe the sheet down to close it. It follows the finger, then the stylesheet's transition takes over from there. */
let swipe: {
  id: number
  y: number
  from: number
  at: number
  last: number
  time: number
  speed: number
  moved: boolean
} | null = null
function letGo() {
  swipe = null
  for (const n of [$('sheet'), $('shade')]) {
    n.classList.remove('held')
    n.style.transform = n.style.opacity = ''
  }
}
$('sheet').onpointerdown = e => {
  if (!e.isPrimary || !((e.target as Element).closest('.grab') || $('sheet').classList.contains('whole'))) return
  swipe = {
    id: e.pointerId,
    y: e.clientY,
    from: 0,
    at: 0,
    last: e.clientY,
    time: e.timeStamp,
    speed: 0,
    moved: false,
  }
}
$('sheet').onpointermove = e => {
  const s = swipe
  if (!s || e.pointerId !== s.id) return
  const by = e.clientY - s.y
  if (!s.moved) {
    if (Math.abs(by) < 6) return
    s.moved = true
    // It may still be opening, so it goes on from where it is now.
    s.from = new DOMMatrix(getComputedStyle($('sheet')).transform).m42 - by
    $('sheet').setPointerCapture(s.id)
    for (const n of [$('sheet'), $('shade')]) n.classList.add('held')
  }
  if (e.clientY !== s.last) {
    s.speed = (e.clientY - s.last) / Math.max(e.timeStamp - s.time, 8)
    s.last = e.clientY
    s.time = e.timeStamp
  }
  const to = s.from + by
  s.at = to < 0 ? to * 0.12 : to // resists upwards
  $('sheet').style.transform = `translateY(${s.at}px)`
  $('shade').style.opacity = String(1 - Math.max(0, s.at) / $('sheet').offsetHeight)
}
let swiped = 0
$('sheet').onpointerup = e => {
  const s = swipe
  if (!s || e.pointerId !== s.id) return
  if (!s.moved) {
    swipe = null
    return
  }
  swiped = e.timeStamp
  const speed = e.timeStamp - s.time > 50 ? 0 : s.speed // px per ms; a resting finger has none
  if (speed > 0.4 || (speed > -0.1 && s.at > $('sheet').offsetHeight * 0.4)) sheet(false)
  else letGo()
}
$('sheet').onpointercancel = e => {
  if (e.pointerId === swipe?.id) letGo()
}
// A swipe that began on a lens must not choose it.
$('sheet').addEventListener(
  'click',
  e => {
    if (e.timeStamp - swiped < 60) {
      e.stopPropagation()
      e.preventDefault()
    }
  },
  true,
)
