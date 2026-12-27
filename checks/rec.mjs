// Records with the real app: pause and return, stop, snapshot, crash, close while recording.
import fs from 'node:fs'
import path from 'node:path'
import { start } from './app.mjs'
export default async ({ ui, ph, st, cmd, ok, sleep, app, data, port }) => {
  const dir = path.join(data, 'captures'),
    ls = () => (fs.existsSync(dir) ? fs.readdirSync(dir) : []),
    wait = async (f, ms = 15000) => {
      const t = Date.now()
      let v
      while (Date.now() - t < ms) {
        v = await st()
        if (f(v)) return v
        await sleep(60)
      }
      return null
    }
  let s = await st()
  ok('folder and room known', s.capture.folder === dir && s.capture.room > 0, JSON.stringify(s.capture))
  await cmd({ do: 'snapshot' })
  s = await wait(v => v.capture.count === 1)
  const png = ls().find(f => f.endsWith('.png')),
    b = fs.readFileSync(path.join(dir, png))
  ok('snapshot in full size', b.readUInt32BE(16) === 1920 && b.readUInt32BE(20) === 1080, `${png} ${b.length}`)
  await cmd({ do: 'captureChoice', choice: { quality: 'small', largest: 'p720', snapshots: 'jpeg' } })
  s = await wait(v => v.capture.choice.largest === 'p720')
  ok('a recording can be smaller', s?.capture.size.join() === '1280,720', JSON.stringify(s?.capture))
  await cmd({ do: 'snapshot' })
  s = await wait(v => v.capture.count === 2)
  const jpg = ls().find(f => f.endsWith('.jpg'))
  ok('snapshot as JPEG', jpg && fs.readFileSync(path.join(dir, jpg)).readUInt16BE(0) === 0xffd8, ls().join())
  await ui.ev("document.body.dispatchEvent(new KeyboardEvent('keydown',{key:'r',bubbles:true}))")
  s = await wait(v => v.capture.recording === 'on')
  ok('records', s)
  await cmd({ do: 'captureChoice', choice: { quality: 'high', largest: 'full', snapshots: 'png' } })
  await sleep(300)
  ok('choices wait for the end', (await st()).capture.choice.quality === 'small')
  await wait(v => v.capture.seconds >= 4)
  ok(
    'crash-safe file is there',
    ls().some(f => f.endsWith('.recording.mp4')),
    ls().join(),
  )
  await ph.ev('ws.close()')
  s = await wait(v => v.capture.recording === 'paused', 6000)
  ok('pauses when the phone is gone', s, s?.phase)
  const at = s?.capture.seconds
  await wait(v => v.phase === 'live' && v.capture.recording === 'on', 12000)
  s = await wait(v => v.capture.seconds >= at + 2)
  ok('goes on when it returns', s, `${at} -> ${s?.capture.seconds}`)
  await cmd({ do: 'record', on: false })
  s = await wait(v => v.capture.count === 3)
  ok(
    'saved',
    s?.capture.saved?.endsWith('.mp4') && s.capture.recording === 'off' && !ls().some(f => /recording|saving/.test(f)),
    ls().join(),
  )
  console.log('FILE', path.join(dir, s.capture.saved))
  await cmd({ do: 'record', on: true })
  await cmd({ do: 'record', on: false })
  s = await wait(v => v.capture.recording === 'off')
  ok(
    'stopping at once leaves nothing half done',
    s && !ls().some(f => /recording|saving/.test(f)),
    s?.problem + ' ' + ls().join(),
  )
  await sleep(1100)
  await cmd({ do: 'record', on: true })
  await wait(v => v.capture.seconds >= 6)
  const before = ls().filter(f => f.endsWith('.mp4') && !f.includes('.recording')).length
  app.kill()
  await sleep(1200)
  ok(
    'killed app leaves the crash-safe file',
    ls().some(f => f.endsWith('.recording.mp4')),
  )
  const again = await start({ data, port, dbg: port + 1002 }),
    u2 = again.ui
  let done = false
  for (let i = 0; i < 120 && !done; i++) {
    await sleep(100)
    done =
      ls().filter(f => f.endsWith('.mp4') && !f.includes('.recording')).length === before + 1 &&
      !ls().some(f => /recording|saving/.test(f))
  }
  ok('next start rescues it', done, ls().join())
  const st2 = () => u2.ev("window.__TAURI_INTERNALS__.invoke('state')")
  await u2.until('!!window.__TAURI_INTERNALS__')
  for (let i = 0; i < 150; i++) {
    if ((await st2()).phase === 'live') break
    await sleep(100)
  }
  ok('phone returns to the new app', (await st2()).phase === 'live')
  await u2.ev("window.__TAURI_INTERNALS__.invoke('command',{c:{do:'record',on:true}})")
  for (let i = 0; i < 100 && (await st2()).capture.seconds < 3; i++) await sleep(100)
  u2.ev("window.__TAURI_INTERNALS__.invoke('plugin:window|close',{label:'main'})").catch(() => {})
  for (let i = 0; i < 80 && !again.gone(); i++) await sleep(100)
  ok(
    'closing saves first, then closes',
    again.gone() &&
      ls().filter(f => f.endsWith('.mp4')).length === before + 2 &&
      !ls().some(f => /recording|saving/.test(f)),
    ls().join(),
  )
  again.kill()
  console.log('DIR', dir)
}
