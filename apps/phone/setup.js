// The first page at home. It comes over plain HTTP, helps to trust the PC's certificate, then goes on to the secure page.
'use strict'
const $ = id => document.getElementById(id),
  [, , setup] = location.pathname.split('/'),
  // Everything behind the # stays on the phone, so the pairing code never travels over plain HTTP.
  code = location.hash.slice(1),
  secure = 'https://' + document.body.dataset.https
let leaving = false

function go() {
  leaving = true
  location.replace(`${secure}/pair/${code}#guided`)
}
/** Any answer counts, also a refusal: it only arrives if the iPhone trusts the certificate. */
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
  $('title').textContent = 'Now two things in Settings'
  $('text').textContent = 'Come back here afterwards. It goes on by itself.'
  $('steps').hidden = false
  $('go').onclick = async () => {
    $('go').disabled = true
    const ok = await trusted()
    $('go').disabled = false
    if (ok) return go()
    $('text').textContent = 'This iPhone doesn’t trust your PC yet. Check both steps.'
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
  $('go').onclick = () => {
    // Safari may drop this page while Settings is open.
    try {
      sessionStorage.setItem('step', setup)
    } catch {}
    download()
    settings()
  }
  let step
  try {
    step = sessionStorage.getItem('step')
  } catch {}
  if (step === setup) settings()
  look()
  setInterval(look, 3000)
  for (const e of ['visibilitychange', 'pageshow', 'focus']) addEventListener(e, look)
}
