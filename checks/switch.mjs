// Scenes in the real app: two lenses and crops, switched with the keys, up to the phone and the finished picture.
import fs from 'node:fs'
import path from 'node:path'
export default async ({ ui, ph, st, cmd, ok, shot, sleep, data }) => {
  const until = async f => {
    const t = Date.now()
    let v
    while (Date.now() - t < 10000) {
      v = await st()
      if (f(v)) return v
      await sleep(60)
    }
    return null
  }
  const press = t => ui.ev(`[...document.querySelectorAll('.panel button')].find(x=>x.textContent==='${t}').click()`),
    tab = t =>
      ui.ev(
        `(()=>{const x=document.querySelector('[data-t=${t}]');if(x.getAttribute('aria-expanded')!=='true')x.click()})()`,
      ),
    key = k =>
      ui.ev(
        `(document.activeElement?.blur(),dispatchEvent(new KeyboardEvent('keydown',{key:'${k}',bubbles:true})),0)`.replace(
          'dispatchEvent',
          'document.body.dispatchEvent',
        ),
      ),
    count = n => ui.until(`document.querySelectorAll('.scene img').length===${n}`)
  let s = await st()
  // Chromium's second test camera only gives a grey depth picture (Y16), which WebRTC never sends.
  const [first, silent, other] = s.camera.lenses.map(l => l.id),
    wide = s.picture
  await tab('Scenes')
  await sleep(400)
  await press('Save current')
  await count(1)
  ok('first scene has its picture', true)
  await cmd({ do: 'camera', lens: silent })
  ok('a lens without a picture shows as such', await until(v => v.phase === 'reconnecting'))
  await key('1')
  ok('and the key of a scene leads out of it', await until(v => /live|weak/.test(v.phase) && v.camera?.lens === first))
  await cmd({ do: 'camera', lens: other })
  ok('another lens', await until(v => v.camera?.lens === other && v.want.lens === other))
  await tab('Camera')
  await sleep(300)
  await ui.ev("[...document.querySelectorAll('.seg button')].find(x=>x.textContent==='1:1').click()")
  ok('a square crop', await until(v => v.picture?.[0] === v.picture?.[1]))
  await tab('Scenes')
  await sleep(400)
  await press('Save current')
  await count(2)
  await sleep(300)
  shot('scenes-app')
  for (const round of [1, 2]) {
    let t = Date.now()
    await key('1')
    s = await until(v => v.camera?.lens === first && String(v.picture) === String(wide))
    ok(`key 1 brings lens and shape back, round ${round}`, s, Date.now() - t + ' ms')
    t = Date.now()
    await key('2')
    s = await until(v => v.camera?.lens === other && v.picture?.[0] === v.picture?.[1])
    ok(`key 2 too, round ${round}`, s, Date.now() - t + ' ms')
  }
  // The last one counts, however fast the keys come.
  for (const k of '12121') await key(k)
  await sleep(4000)
  s = await st()
  ok(
    'fast keys end at the last one',
    s.camera.lens === first && s.want.lens === first && String(s.picture) === String(wide),
    JSON.stringify([s.camera.lens === first, s.want.lens === first, s.picture]),
  )
  ok(
    'the phone shows the same lens',
    (await ph.ev("document.querySelector('#video').srcObject.getVideoTracks()[0].getSettings().deviceId")) === first,
  )
  ok('video goes on', s.phase === 'live' && s.stats.fps > 10, s.stats?.fps)
  const saved = JSON.parse(fs.readFileSync(path.join(data, 'interface.json'), 'utf8'))
  ok(
    'both are stored with their lens',
    saved.scenes.length === 2 && saved.scenes[0].lens.id === first && saved.scenes[1].lens.id === other,
  )
}
