import { browser } from './cdp.mjs'
const b = await browser(),
  D = import.meta.dirname
let n = 0,
  bad = 0
const ok = (t, v, x = '') => {
  n++
  if (!v) {
    bad++
    console.log('FAIL', t, x)
  }
}
await b.send('Emulation.setDefaultBackgroundColorOverride', { color: { r: 0, g: 0, b: 0, a: 255 } })
const go = async (q, w = 1180, h = 760) => {
  await b.size(w, h)
  await b.send('Page.navigate', { url: 'http://localhost:5173/?' + q })
  await b.sleep(150)
  await b.until("document.querySelector('.win')&&window.fake")
  await b.sleep(450)
}
const calls = k => b.ev(`window.fake.calls.filter(c=>c.do==='${k}')`),
  rec = () => b.ev("document.querySelector('.rec')?.textContent")
await go('s=live')
ok('ready', (await rec()) === 'Record')
await b.key('r')
await b.sleep(80)
ok('R starts', (await calls('record'))[0]?.on === true && (await rec()) === '00:00')
await b.key('r')
await b.sleep(80)
ok('R stops, then saves', (await calls('record'))[1]?.on === false && /Saving/.test(await rec()))
await b.key('r')
await b.sleep(60)
ok('no start while saving', (await calls('record')).length === 2)
await b.sleep(500)
ok(
  'says so',
  /Recording saved/.test(await b.ev("document.querySelector('.pill').textContent")) && (await rec()) === 'Record',
)
ok('folder button follows', await b.ev('!!document.querySelector(\'[aria-label="Show in folder"]\')'))
await b.key('s')
await b.sleep(250)
ok(
  'S takes a snapshot',
  (await calls('snapshot')).length === 1 &&
    /Snapshot saved/.test(await b.ev("document.querySelector('.pill').textContent")),
)
await b.shot(D + '/out/rc-saved.png')
await b.key('s', 2)
await b.key('r', 2)
await b.sleep(60)
ok('Ctrl+S and Ctrl+R do nothing', (await calls('snapshot')).length === 1 && (await calls('record')).length === 2)
await b.ev("document.querySelector('[data-t=Phones]').click()")
await b.sleep(300)
await b.ev("document.querySelector('.phones input').focus()")
await b.key('r')
await b.key('s')
await b.sleep(60)
ok('typing a name records nothing', (await calls('record')).length === 2 && (await calls('snapshot')).length === 1)
await go('s=waiting')
ok('nothing to record without a phone', await b.ev("!document.querySelector('.capture')"))
await b.key('r')
await b.key('s')
ok('keys neither', !(await calls('record')).length && !(await calls('snapshot')).length)
await go('s=reconnecting&rec=paused')
ok(
  'paused is explained',
  /12:34Paused/.test(await rec()) &&
    (await b.ev("!document.querySelector('.rec').disabled&&document.querySelector('[aria-label=Snapshot]').disabled")),
)
await b.shot(D + '/out/rc-paused.png')
await go('s=live&rec=on&low')
ok('low space', /4 min left/.test(await b.ev("document.querySelector('.capture').textContent")))
await b.shot(D + '/out/rc-low.png')
for (const [w, h] of [
  [640, 460],
  [1180, 760],
])
  for (const q of ['rec=on&low', 'rec=paused&low&s=reconnecting', 'rec=saving']) {
    await go('s=live&' + q, w, h)
    const o = await b.ev(
      "[...document.querySelectorAll('.capture,.capture button')].filter(e=>{const r=e.getBoundingClientRect();return r.right>innerWidth||r.left<0||r.bottom>innerHeight||e.scrollWidth>e.clientWidth+1}).length+(document.querySelector('.stats').getBoundingClientRect().right>document.querySelector('.capture').getBoundingClientRect().left?100:0)",
    )
    ok(`fits ${w} ${q}`, !o, o)
    if (w === 640) await b.shot(D + `/out/rc-${q.split('&')[0].slice(4)}-small.png`)
  }
await go('s=live&low')
await b.ev("document.querySelector('[data-t=Settings]').click()")
await b.sleep(300)
await b.ev("[...document.querySelectorAll('.frame nav button')].find(x=>x.textContent==='Recording').click()")
await b.sleep(250)
await b.shot(D + '/out/rc-settings.png')
await b.ev("[...document.querySelectorAll('.set-row button')].find(x=>x.textContent==='Change').click()")
ok('folder can be chosen', (await calls('chooseFolder')).length === 1)
const seg = (l, t) =>
    `[...document.querySelectorAll('[aria-label="${l}"] button')].find(x=>x.textContent.startsWith('${t}'))`,
  row = t => b.ev(`[...document.querySelectorAll('.set-row')].find(x=>x.textContent.startsWith('${t}')).textContent`),
  space = await row('Space left')
ok(
  'quality says what a minute needs',
  /Small47 MBStandard93 MBHigh190 MB/.test(await row('Quality')),
  await row('Quality'),
)
await b.ev(seg('Quality', 'High') + '.click()')
await b.ev(seg('Size', '720p') + '.click()')
await b.ev(seg('Snapshots', 'JPEG') + '.click()')
await b.sleep(80)
ok(
  'choices are sent together',
  JSON.stringify((await calls('captureChoice')).at(-1).choice) ===
    '{"quality":"high","largest":"p720","snapshots":"jpeg"}',
)
ok('the size follows', /Now 1280 × 720/.test(await row('Size')), await row('Size'))
ok('so does the space left', (await row('Space left')) !== space)
await b.shot(D + '/out/rc-choices.png')
await b.ev("fake.set({capture:{...fake.state().capture,recording:'on'}})")
await b.sleep(80)
ok(
  'nothing changes during a recording',
  await b.ev("[...document.querySelectorAll('.page .seg button')].every(x=>x.disabled&&x.title)"),
)
await b.shot(D + '/out/rc-locked.png')
await b.ev("fake.set({capture:{...fake.state().capture,recording:'off'}})")
await b.key('r')
await b.sleep(50)
ok('no recording from inside Settings', !(await calls('record')).length)
ok('no script errors', !b.errors.length, b.errors.join('\n'))
console.log(`${n - bad}/${n}`)
b.close()
process.exit()
