// Installs the test version, updates it through a local feed, removes it again.
import { spawn, execFileSync } from 'node:child_process'
import fs from 'node:fs'
import http from 'node:http'
import os from 'node:os'
import path from 'node:path'
import { page } from './cdp.mjs'
const T = import.meta.dirname,
  NS = import.meta.dirname + '/../target/release/bundle/nsis/',
  NAME = 'Iris Update Test',
  dir = path.join(process.env.LOCALAPPDATA, NAME),
  sleep = ms => new Promise(r => setTimeout(r, ms))
let n = 0,
  bad = 0
const ok = (t, v, x = '') => {
  n++
  if (!v) bad++
  console.log(v ? 'ok  ' : 'FAIL', t, x)
}
const reg = () => {
  try {
    return execFileSync('reg', [
      'query',
      'HKCU\\Software\\Microsoft\\Windows\\CurrentVersion\\Uninstall\\' + NAME,
      '/v',
      'DisplayVersion',
    ])
      .toString()
      .match(/REG_SZ\s+(\S+)/)?.[1]
  } catch {
    return null
  }
}
if (fs.existsSync(dir) || reg()) throw Error('already installed')
const exe = v => `${NS}${NAME}_${v}_x64-setup.exe`,
  sig = f => fs.readFileSync(f, 'utf8').trim()
let feed = null
http
  .createServer((q, r) => {
    if (q.url === '/latest.json') {
      if (!feed) {
        r.statusCode = 404
        return r.end()
      }
      return r.end(JSON.stringify(feed))
    }
    if (q.url === '/setup.exe') {
      r.setHeader('content-length', fs.statSync(exe('0.2.0')).size)
      return fs.createReadStream(exe('0.2.0')).pipe(r)
    }
    r.statusCode = 404
    r.end()
  })
  .listen(8791, '127.0.0.1')
const offer = (version, signature) => ({
  version,
  platforms: { 'windows-x86_64': { signature, url: 'http://127.0.0.1:8791/setup.exe' } },
})
const list = async (p, s = 200) => {
  for (let i = 0; i < s; i++) {
    try {
      const t = (await (await fetch(`http://127.0.0.1:${p}/json`)).json()).find(
        x => x.type === 'page' && x.url !== 'about:blank' && !x.url.startsWith('edge'),
      )
      if (t) return t
    } catch {}
    await sleep(150)
  }
  throw Error('no page')
}
let app
try {
  execFileSync(exe('0.1.0'), ['/S'])
  ok('installs', reg() === '0.1.0', reg())
  ok(
    'files',
    ['iris-desktop.exe', 'iris_camera.dll', 'iris_driver.dll'].every(f => fs.existsSync(path.join(dir, f))),
    fs.readdirSync(dir).join(),
  )
  const data = fs.mkdtempSync(path.join(os.tmpdir(), 'iris-up-')),
    port = 9950,
    dbg = 9960
  app = spawn(path.join(dir, 'iris-desktop.exe'), [], {
    env: {
      ...process.env,
      IRIS_DATA: data,
      IRIS_LOOPBACK_PORT: String(port),
      IRIS_WEBVIEW_ARGS: `--remote-debugging-port=${dbg}`,
    },
    stdio: 'inherit',
  })
  let gone = false
  app.on('exit', () => (gone = true))
  let ui = await page((await list(dbg)).webSocketDebuggerUrl)
  await ui.until('!!window.__TAURI_INTERNALS__')
  const st = () => ui.ev("window.__TAURI_INTERNALS__.invoke('state')"),
    cmd = c => ui.ev(`window.__TAURI_INTERNALS__.invoke('command',{c:${JSON.stringify(c)}})`)
  const rest = async () => {
    for (let i = 0; i < 150; i++) {
      await sleep(100)
      const u = (await st()).update
      if (!['checking', 'downloading', 'idle'].includes(u.is)) return u
    }
    return (await st()).update
  }
  const go = async f => {
    feed = f
    await cmd({ do: 'updateCheck' })
    return rest()
  }
  let s = await st()
  ok('starts as 0.1.0', s.version === '0.1.0' && s.update.is === 'idle', JSON.stringify(s.update))
  if (!process.argv[2]) {
    ok('no release', (await go(null)).problem === 'noRelease')
    ok('same version', (await go(offer('0.1.0', sig(exe('0.2.0') + '.sig')))).is === 'latest')
    ok('foreign key is refused', (await go(offer('0.2.0', sig(T + '/out/foreign.sig')))).problem === 'signature')
    ok('false version is refused', (await go(offer('0.3.0', sig(exe('0.2.0') + '.sig')))).problem === 'signature')
  }
  feed = offer('0.2.0', sig(exe('0.2.0') + '.sig'))
  if (!process.argv[2]) await cmd({ do: 'updateCheck' })
  const t = Date.now()
  let u
  while ((u = (await st()).update).is !== 'ready' && Date.now() - t < 30000) await sleep(200)
  ok(
    'genuine one is ready',
    u.is === 'ready' && u.version === '0.2.0',
    JSON.stringify(u) + ' ' + (Date.now() - t) + ' ms',
  )
  await sleep(1500)
  ok('still running the old one', !gone && reg() === '0.1.0')
  await ui.ev("document.querySelector('[data-t=Settings]').click()")
  await sleep(500)
  await ui.shot(T + '/out/ready.png')
  await ui.ev("[...document.querySelectorAll('.set-row button')].find(b=>b.textContent==='Restart to update').click()")
  for (let i = 0; i < 100 && !gone; i++) await sleep(100)
  ok('old app closes', gone)
  await sleep(1500)
  const t2 = Date.now()
  ui = await page((await list(dbg)).webSocketDebuggerUrl)
  await ui.until('!!window.__TAURI_INTERNALS__')
  s = await st()
  ok('new app opens by itself', s.version === '0.2.0', s.version + ' ' + (Date.now() - t2) + ' ms')
  ok('windows lists the new version', reg() === '0.2.0')
} catch (e) {
  ok('ran to the end', false, e.stack)
} finally {
  try {
    const id = execFileSync('powershell.exe', [
      '-NoProfile',
      '-Command',
      `(Get-Process iris-desktop -ErrorAction SilentlyContinue | ? Path -like '*${NAME}*').Id`,
    ])
      .toString()
      .trim()
      .split(/\s+/)
      .filter(Boolean)
    for (const i of id) process.kill(+i)
  } catch (e) {
    console.log(e.message)
  }
  await sleep(800)
  const un = path.join(dir, 'uninstall.exe')
  if (fs.existsSync(un)) {
    execFileSync(un, ['/S', '_?=' + dir])
    for (let i = 0; i < 100 && reg(); i++) await sleep(100)
    await sleep(500)
    try {
      fs.unlinkSync(un)
      fs.rmdirSync(dir)
    } catch {}
  }
  ok('uninstalls', !fs.existsSync(dir) && !reg())
  console.log(`${n - bad}/${n}`)
  process.exit()
}
