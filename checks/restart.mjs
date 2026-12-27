// Starting the setup again and resetting, in the real app with the simulated phone.
import fs from 'node:fs'
import path from 'node:path'
export default async ({ ui, ph, st, cmd, phase, ok, shot, sleep, data, port }) => {
  const until = async f => {
      const t = Date.now()
      let v
      while (Date.now() - t < 10000) {
        v = await st()
        if (f(v)) return v
        await sleep(60)
      }
      return null
    },
    read = f => fs.readFileSync(path.join(data, f), 'utf8'),
    json = f => JSON.parse(read(f)),
    press = (where, t) =>
      ui.ev(`[...document.querySelectorAll('${where} button')].find(x=>x.textContent.includes('${t}')).click()`),
    settings = async t => {
      await ui.ev("document.querySelector('[data-t=Settings]').click()")
      await sleep(300)
      await press('.settings .card', t)
    }
  // Without a graphics card the picture is slow, which counts as weak.
  const live = async () => {
    const s = await until(v => v.phase === 'live' || v.phase === 'weak')
    if (!s) throw Error('no picture, but ' + (await st()).phase)
    return s
  }
  await cmd({ do: 'feed', on: true })
  await cmd({ do: 'keepRunning', on: false })
  let s = await until(v => v.feed)
  const phone = s.devices[0].id,
    feed = s.feed,
    ca = fs.readFileSync(path.join(data, 'certificates/ca.cer')),
    photos = s.capture.folder
  await cmd({ do: 'snapshot' })
  await until(v => v.capture.count === 1)
  const taken = fs.readdirSync(photos).length

  // Again, and back. The phone stays connected all the while.
  await settings('Start again')
  await phase('firstRun')
  await ui.until("/Where will you use/.test(document.body.innerText)&&document.querySelector('.solo')")
  await sleep(2500)
  // The point below the drawings, where the backdrop of the video would be.
  const behind = shot('again').split(' ')[4]
  ok('no picture behind it', Math.max(...behind.split(',')) < 20, behind)
  s = await st()
  ok(
    'the setup starts again and forgets nothing',
    s.again && s.devices[0]?.id === phone && s.useLocal && s.feed === feed,
  )
  await press('.msg', 'Cancel')
  s = await live()
  await sleep(700)
  ok('going back brings the picture', !s.again && s.stats.fps > 0 && (await ui.ev("!document.querySelector('.solo')")))
  await cmd({ do: 'setUpAgain' })
  await phase('firstRun')
  await cmd({ do: 'use', via: 'tailscale' })
  await until(v => v.useTailscale)
  await cmd({ do: 'startOver' })
  s = await phase('firstRun')
  ok('another way to connect is only tried', !s.useTailscale && s.useLocal && s.prefer === 'local')
  await cmd({ do: 'hideCode' })
  await live()

  // Again, up to the picture.
  await cmd({ do: 'setUpAgain' })
  await phase('firstRun')
  await ui.until("document.querySelector('.doors button')")
  await ui.ev("document.querySelectorAll('.doors button')[0].click()")
  s = await until(v => v.phase === 'waiting' && v.steps)
  ok('one code for everything, although a phone is paired', s?.again)
  await ph.send('Page.navigate', { url: s.steps.url })
  s = await phase('approval', 15000)
  await cmd({ do: 'decide', id: s.approval.id, allow: true })
  await ph.until("/Start camera/.test(document.querySelector('#go')?.textContent)")
  await ph.ev("document.querySelector('#go').click()")
  s = await live()
  ok('a phone ends it', !s.again)
  ok('and is still listed once', s.devices.length === 1 && s.devices[0].id === phone)
  await ui.until("document.querySelector('.offer button')")
  await press('.offer', 'Later')
  await sleep(500)

  // Everything gone.
  await settings('Reset')
  await sleep(200)
  ok('reset asks first', (await st()).devices.length > 0 && (await ui.ev("!!document.querySelector('.sure')")))
  shot('reset-asks')
  await press('.sure', 'Reset')
  await phase('firstRun')
  await ph.until("/removed/.test(document.querySelector('#title').textContent)")
  ok('the phone is told', true)
  await sleep(1500)
  s = await st()
  ok(
    'like a first start',
    !s.again &&
      !s.devices.length &&
      !s.useLocal &&
      !s.feed &&
      !s.picture &&
      s.keepsRunning &&
      !s.want.lens &&
      !s.problem,
    JSON.stringify(s),
  )
  const set = json('settings.json')
  ok(
    'nothing is left on the disk',
    !json('phones.json').length && !set.local && !set.feed && set.keepRunning === null && !feed.includes(set.feedKey),
  )
  ok('the interface forgot it too', json('interface.json').welcomed === false)
  ok('the certificate is a new one', !ca.equals(fs.readFileSync(path.join(data, 'certificates/ca.cer'))))
  ok('snapshots stay', fs.readdirSync(photos).length === taken)
  ok('nobody listens anymore', await ph.ev(`fetch('https://127.0.0.1:${port}/').then(()=>false,()=>true)`))

  // And from the start.
  await ui.ev("document.querySelectorAll('.doors button')[0].click()")
  s = await until(v => v.steps)
  const old = await ph.ev(`fetch('https://127.0.0.1:${port}/',{cache:'no-store'}).then(r=>r.status)`)
  ok('the old phone is refused', old === 403, old)
  await ph.send('Page.navigate', { url: s.steps.url })
  s = await phase('approval', 15000)
  await cmd({ do: 'decide', id: s.approval.id, allow: true })
  await ph.until("/Start camera/.test(document.querySelector('#go')?.textContent)")
  await ph.ev("document.querySelector('#go').click()")
  s = await live()
  ok('and pairs again', s.devices.length === 1 && s.devices[0].id !== phone)
}
