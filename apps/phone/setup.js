// The first page at home. It comes over plain HTTP, helps to trust the PC's certificate, then goes on to the secure page.
'use strict'
const $ = id => document.getElementById(id),
  [, , setup] = location.pathname.split('/'),
  // Everything behind the # stays on the phone, so the pairing code never travels over plain HTTP.
  code = location.hash.slice(1),
  secure = 'https://' + document.body.dataset.https
let leaving = false
const android = /Android/.test(navigator.userAgent),
  // Firefox has its own list of certificates. It only looks at the phone's after a change in a hidden menu.
  firefox = android && /Firefox/.test(navigator.userAgent),
  device = android ? 'phone' : 'iPhone'
if (android) {
  $('device').textContent = device
  $('next').textContent = 'Tap Continue to download its certificate.'
  $('steps').replaceChildren($('android').content)
  if (firefox) $('steps').append($('firefox').content)
}

function go() {
  leaving = true
  location.replace(`${secure}/pair/${code}#guided`)
}
/** Any answer counts, also a refusal: it only arrives if the phone trusts the certificate. */
const trusted = () =>
  fetch(secure, { mode: 'no-cors', cache: 'no-store', signal: AbortSignal.timeout(4000) }).then(
    () => true,
    () => false,
  )
async function look() {
  if (leaving || document.visibilityState !== 'visible') return
  if ((await trusted()) && !leaving) go()
}
const download = () => {
  location.href = '/ca/' + setup
}

function settings() {
  $('mark').hidden = true
  $('title').textContent = android ? 'Now add it in Settings' : 'Now two things in Settings'
  $('text').textContent =
    'Come back here afterwards. It goes on by itself.' +
    (android ? ' Your phone asks for its PIN, or to set one first.' : '')
  $('steps').hidden = false
  $('go').onclick = async () => {
    $('go').disabled = true
    const ok = await trusted()
    $('go').disabled = false
    if (ok) return go()
    $('text').textContent = android
      ? 'This phone doesn’t trust your PC yet. Check the steps, then close the browser completely and scan again.'
      : 'This iPhone doesn’t trust your PC yet. Check both steps.'
    // The check itself may be what fails. Safari then warns, or simply opens the page.
    more('Open anyway', go)
  }
  more('Download again', download)
}
const more = (text, act) => {
  $('more').hidden = false
  $('more').textContent = text
  $('more').onclick = act
}

if (!/^[0-9a-f]+$/.test(code)) {
  $('title').textContent = 'Scan the code again'
  $('text').textContent = 'Use the Camera app and the code on your PC.'
  $('go').hidden = $('way').hidden = true
} else {
  const start = () => {
    // Safari may drop this page while Settings is open.
    try {
      sessionStorage.setItem('step', setup)
    } catch {}
    download()
    settings()
  }
  $('go').onclick = start
  let step
  try {
    step = sessionStorage.getItem('step')
  } catch {}
  if (step === setup) settings()
  else if (firefox) {
    $('title').textContent = 'Better in another browser'
    $('text').textContent =
      'Firefox ignores certificates you add to your phone. Copy this page’s address and open it in Chrome or Samsung Internet. Or choose Tailscale on your PC.'
    $('go').hidden = true
    more('Stay in Firefox', () => {
      $('go').hidden = false
      start()
    })
  }
  look()
  setInterval(look, 3000)
  for (const e of ['visibilitychange', 'pageshow', 'focus']) addEventListener(e, look)
}
