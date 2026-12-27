// The real app on loopback, with a headless Edge or Chrome standing in for the phone.
import { spawn } from 'node:child_process'
import fs from 'node:fs'
import os from 'node:os'
import path from 'node:path'
import { EDGE, MORE, page } from './cdp.mjs'
import { list, shot as picture, start } from './app.mjs'
const D = import.meta.dirname,
  data = fs.mkdtempSync(path.join(os.tmpdir(), 'iris-e2e-app-')),
  root = import.meta.dirname + '/..',
  sleep = ms => new Promise(r => setTimeout(r, ms))
const port = 9000 + Math.floor(Math.random() * 900),
  dbg = port + 1000
const res = []
const ok = (n, v, x = '') => {
  res.push([!!v, n, x])
  console.log(v ? 'ok  ' : 'FAIL', n, x)
}
const shot = f => picture(app.pid, `${D}/out/${f}.png`)
fs.mkdirSync(D + '/out', { recursive: true })
let edge, app
try {
  app = await start({ data, port, dbg, stdio: 'inherit' })
  const { ui } = app
  await ui.until('!!window.__TAURI_INTERNALS__').catch(async e => {
    console.log(await ui.ev('location.href+document.body.innerText'))
    throw e
  })
  const st = () => ui.ev("window.__TAURI_INTERNALS__.invoke('state')"),
    cmd = c => ui.ev(`window.__TAURI_INTERNALS__.invoke('command',{c:${JSON.stringify(c)}})`)
  const phase = async (p, ms = 9000) => {
    const t = Date.now()
    let s
    do {
      s = await st()
      if (s.phase === p) return s
      await sleep(50)
    } while (Date.now() - t < ms)
    throw Error(`wanted ${p}, got ${s.phase} ${s.problem || ''}`)
  }
  await phase('firstRun')
  await ui.until("document.querySelector('.doors button')")
  ok('first run is shown', true)
  shot('app-first')
  await ui.ev("document.querySelectorAll('.doors button')[0].click()")
  await ui.until('/Scan with your phone/.test(document.body.innerText)')
  let s = await st()
  ok(
    'one code for certificate and pairing',
    /^http:\/\/127\.0\.0\.1:\d+\/start\/\w+#\w+$/.test(s.steps?.url),
    s.steps?.url,
  )
  const first = s.steps.url,
    pd = fs.mkdtempSync(path.join(os.tmpdir(), 'iris-phone-'))
  edge = spawn(
    EDGE,
    [
      '--headless=new',
      ...MORE,
      '--no-first-run',
      '--remote-debugging-port=' + (dbg + 1),
      '--user-data-dir=' + pd,
      '--ignore-certificate-errors',
      '--allow-loopback-in-peer-connection',
      '--use-fake-device-for-media-stream=device-count=3,fps=30',
      '--use-fake-ui-for-media-stream',
      '--disable-background-timer-throttling',
      '--disable-renderer-backgrounding',
      '--window-size=430,932',
      s.steps.url,
    ],
    { stdio: 'ignore' },
  )
  const ph = await page((await list(dbg + 1)).webSocketDebuggerUrl)
  globalThis.D2 = { ph, st }
  await ph.size(430, 932, 2)
  // It trusts every certificate, so the first page goes on at once.
  s = await phase('approval')
  await ph.until("document.querySelectorAll('.digits b').length===4")
  ok(
    'same number on both',
    (await ph.ev("[...document.querySelectorAll('.digits b')].map(b=>b.textContent).join('')")) === s.approval.digits,
  )
  await ph.shot(D + '/out/ph-approve.png')
  // Like the iPhone's code scanner: a preview asks first, then Safari opens the same address.
  const before = s.approval.id
  ok('the link stays in the address bar', await ph.ev("location.pathname.startsWith('/pair/')"))
  await ph.ev('location.reload()')
  for (let i = 0; i < 100 && s.approval?.id === before; i++) {
    await sleep(50)
    s = await st()
  }
  await ph.until("document.querySelectorAll('.digits b').length===4")
  ok(
    'the same link asks again, with a number of its own',
    s.approval.id !== before &&
      (await ph.ev("[...document.querySelectorAll('.digits b')].map(b=>b.textContent).join('')")) === s.approval.digits,
  )
  await sleep(300)
  shot('app-approve')
  await ui.ev("document.querySelector('.msg .main').click()")
  s = await phase('connecting')
  ok(
    'the first page is closed again',
    !s.steps &&
      (await fetch(first).then(
        () => 0,
        () => 1,
      )),
  )
  await ph.until("/Start camera/.test(document.querySelector('#go').textContent)")
  ok('used code left the address bar', await ph.ev("location.pathname==='/'"))
  await sleep(300)
  await ph.shot(D + '/out/ph-start.png')
  let t = Date.now()
  await ph.ev("document.querySelector('#go').click()")
  s = await phase('live', 12000)
  ok('live after', true, Date.now() - t + ' ms')
  await sleep(3500)
  s = await st()
  ok('receives video', s.stats.fps > 20, JSON.stringify(s.stats))
  ok('picture size known', s.picture?.[0] > 300, String(s.picture))
  console.log('phone says', JSON.stringify(s.camera))
  await ph.shot(D + '/out/ph-live.png')
  const px = shot('app-live')
    .split(' ')
    .map(c => c.split(',').map(Number))
  ok('video is visible on screen', px[0][1] > 80 && px[1][1] > 80, px.join(' | '))
  await ui.ev("[...document.querySelectorAll('.offer button')].find(b=>/Later|Done/.test(b.textContent)).click()")
  await sleep(900)
  const after = shot('app-whole')
    .split(' ')
    .map(c => c.split(',').map(Number))
  ok('controls come in and the video moves over', after[0][1] > 80 && (await ui.ev("!document.querySelector('.solo')")))
  ok('footer and sidebar stay black', Math.max(...after[2], ...after[3]) < 5, after.join(' | '))
  ok('the backdrop fills the preview around the video', after[4][1] > 20 && after[4][1] < 80, after.join(' | '))
  globalThis.X = { ui, ph, st, cmd, phase, ok, shot, sleep, app, data, port, root, s }
  if (process.argv[2]) await (await import('./' + process.argv[2])).default(globalThis.X)
  await ui.collect?.()
  ok('no script errors', !ui.errors.length && !ph.errors.length, JSON.stringify([ui.errors, ph.errors]))
} catch (e) {
  try {
    const u = globalThis.D2
    console.log('PC', JSON.stringify(await u.st()).slice(0, 1500))
    console.log(
      'PHONE',
      await u.ph.ev(
        "JSON.stringify({view:document.body.dataset.view,title:document.querySelector('#title').textContent,ws:ws?.readyState,pc:pc&&[pc.connectionState,pc.iceConnectionState,pc.signalingState],status,detail,lenses,want,ans:pc?.remoteDescription?.sdp.slice(0,1400)})",
      ),
      u.ph.errors,
    )
  } catch (x) {
    console.log(x.message)
  }
  ok('ran to the end', false, e.stack)
} finally {
  edge?.kill()
  app?.kill()
  await sleep(500)
  console.log(res.filter(r => r[0]).length + '/' + res.length)
  process.exit()
}
