export default async ({ ui, ph, st, cmd, phase, ok, shot, sleep, port }) => {
  const wait = async (f, ms = 8000) => {
    const t = Date.now()
    let v
    while (Date.now() - t < ms) {
      v = await st()
      if (f(v)) return v
      await sleep(60)
    }
    return null
  }
  // glide: capture on the way
  await ui.ev(
    "document.documentElement.removeAttribute('data-instant');document.querySelector('[data-t=Camera]').click()",
  )
  await sleep(120)
  shot('glide-mid')
  await sleep(700)
  shot('glide-end')
  await ui.ev("document.querySelector('[data-t=Camera]').click()")
  await sleep(900)
  shot('panel-open')
  // rapid reversals must end in the right place
  for (let i = 0; i < 7; i++) {
    await ui.ev(
      "document.documentElement.removeAttribute('data-instant');document.querySelector('[data-t=Camera]').click()",
    )
    await sleep(70)
  }
  await sleep(800)
  const g = shot('glide-rapid').split(' ')[1].split(',')
  ok('video visible after rapid panel clicks', +g[1] > 80, g.join())
  let s = await st()
  ok('two lenses offered', s.camera.lenses.length === 3, s.camera.lenses.map(l => l.label).join())
  const other = s.camera.lenses.find(l => /2/.test(l.label)).id
  await cmd({ do: 'camera', lens: other })
  s = await wait(v => v.camera?.lens === other)
  ok('PC switches the lens', s)
  await sleep(1500)
  s = await st()
  ok('video goes on after the switch', s.phase === 'live' && s.stats.fps > 15, s.stats?.fps)
  await cmd({ do: 'mode', mode: 'remote' })
  s = await wait(v => v.stats?.height === 720)
  ok('Remote mode changes the real size', s, JSON.stringify((await st()).stats))
  await cmd({ do: 'mode', mode: 'call' })
  s = await wait(v => v.stats?.height === 1080)
  ok('and back to Call', s)
  // framing on the real picture
  await ui.ev(
    "window.__TAURI_INTERNALS__.invoke('look',{look:{brightness:0,contrast:0,saturation:0,temperature:0,aspect:1,zoom:1,x:0,y:0,turns:1,mirror:false}})",
  )
  await sleep(250)
  s = await st()
  ok('crop and rotate change the output', s.picture[0] === s.picture[1], String(s.picture))
  shot('square')
  await ui.ev("window.__TAURI_INTERNALS__.invoke('look',{look:{}})")
  await sleep(300)
  // stop on the phone, then start again
  await ph.ev("document.querySelector('#stop').click()")
  ok('Stop on the phone shows on the PC', await phase('stopped').then(() => 1))
  await sleep(500)
  shot('stopped')
  await ph.ev("document.querySelector('#go').click()")
  await phase('live', 12000)
  ok('starts again', true)
  // connection drops without a goodbye
  await ph.send('Network.enable')
  await ph.ev('ws.close()')
  await phase('reconnecting').catch(() => {})
  let t = Date.now()
  await phase('live', 12000)
  ok('reconnects on its own', true, Date.now() - t + ' ms')
  t = Date.now()
  await ph.send('Page.navigate', { url: `https://127.0.0.1:${port}/` })
  await sleep(1500)
  if (
    await ph.ev(
      "document.body.dataset.view!=='live'&&/Start/.test(document.querySelector('#go').textContent)&&!document.querySelector('#go').disabled",
    )
  )
    await ph.ev("document.querySelector('#go').click()")
  await phase('live', 12000)
  ok('remembered phone needs no code', true, Date.now() - t + ' ms')
  // two minutes of numbers would be better; this only catches fast leaks and growing delay
  const a = await st()
  await sleep(6000)
  const b = await st()
  ok('steady', b.stats.fps > 25 && b.stats.receiveMs < 60, `${JSON.stringify(a.stats)} -> ${JSON.stringify(b.stats)}`)
  await cmd({ do: 'revoke', id: b.devices[0].id })
  await phase('waiting')
  await ph.until("/removed/.test(document.querySelector('#title').textContent)")
  ok('revoked phone is told and cut off', true)
  const c = await ph.ev("fetch('/').then(r=>r.status)")
  ok('and refused from then on', c === 403, c)
  await sleep(400)
  shot('after-revoke')
  await ph.shot(import.meta.dirname + '/out/ph-removed.png')
}
