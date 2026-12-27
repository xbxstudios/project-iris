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
  await b.sleep(400)
}
const page = t => b.ev(`[...document.querySelectorAll('.frame nav button')].find(x=>x.textContent==='${t}').click()`),
  calls = () => b.ev("window.fake.calls.filter(c=>c.do!=='place')")
await go('s=live')
await b.ev("(()=>{const x=document.querySelector('[data-t=Settings]');x.focus();x.click()})()")
await b.sleep(400)
ok('opens', await b.ev("document.querySelector('dialog').open"))
ok('focus is inside', await b.ev("document.querySelector('dialog').contains(document.activeElement)"))
await b.shot(D + '/out/st-General.png')
await b.ev("document.querySelector('.set-row.sw').click()")
await b.sleep(60)
ok(
  'start with Windows',
  (await calls()).some(c => c.do === 'startWithWindows' && c.on) &&
    (await b.ev("document.querySelector('.set-row.sw').getAttribute('aria-checked')==='true'")),
)
const sw = t => `[...document.querySelectorAll('.set-row.sw')].find(x=>x.textContent.startsWith('${t}'))`
await b.ev(sw('Keep running') + '.click()')
await b.sleep(60)
ok(
  'closing can quit',
  (await calls()).some(c => c.do === 'keepRunning' && !c.on) &&
    (await b.ev(sw('Keep running') + ".getAttribute('aria-checked')==='false'")),
)
ok(
  'feed is off at first',
  await b.ev(sw('OBS feed') + ".getAttribute('aria-checked')==='false'&&!document.querySelector('.feed')"),
)
await b.ev(sw('OBS feed') + '.click()')
await b.sleep(100)
ok(
  'feed shows its address',
  (await calls()).some(c => c.do === 'feed' && c.on) &&
    (await b.ev("/^http:\\/\\/127\\.0\\.0\\.1:8481\\//.test(document.querySelector('.feed code').textContent)")),
)
await b.shot(D + '/out/st-Feed.png')
await b.ev(sw('OBS feed') + '.click()')
await b.sleep(100)
ok('feed is off again', await b.ev("!document.querySelector('.feed')"))
await b.ev(
  "[...document.querySelectorAll('.set-row')].find(x=>x.textContent.startsWith('Log')).querySelector('button').click()",
)
ok(
  'the log opens',
  (await calls()).some(c => c.do === 'open' && c.what === 'log'),
)
const row = t => `[...document.querySelectorAll('.card button')].find(x=>x.textContent==='${t}')`,
  did = async c => (await calls()).some(x => x.do === c)
await b.ev(row('Reset') + '.click()')
await b.sleep(100)
ok(
  'reset asks first',
  !(await did('reset')) && (await b.ev("/be undone/.test(document.querySelector('.sure').textContent)")),
)
ok('Enter is the way out', await b.ev("document.activeElement.textContent==='Cancel'"))
await b.shot(D + '/out/st-Reset.png')
await b.ev(row('Cancel') + '.click()')
await b.sleep(60)
ok('and can be left', !(await did('reset')) && (await b.ev("!document.querySelector('.sure')")))
await b.ev("window.fake.set({capture:{...window.fake.state().capture,recording:'on'}})")
await b.sleep(60)
ok('neither during a recording', await b.ev(`${row('Reset')}.disabled&&${row('Start again')}.disabled`))
await b.ev("window.fake.set({capture:{...window.fake.state().capture,recording:'off'}})")
await b.ev("fake.set({problem:'The OBS feed can’t start.'})")
await b.sleep(400)
ok(
  'a problem can be read here',
  await b.ev(
    "(()=>{const p=document.querySelector('dialog .pill.on'),r=p.getBoundingClientRect();return p.textContent==='The OBS feed can’t start.'&&r.bottom<innerHeight&&getComputedStyle(p).opacity==='1'})()",
  ),
)
await b.shot(D + '/out/st-Problem.png')
await b.ev('fake.set({problem:null})')
await page('Connection')
await b.sleep(250)
await b.shot(D + '/out/st-Connection.png')
await b.ev("document.querySelector('.set-row.sw').click()")
await b.sleep(60)
ok('last connection cannot be turned off', await b.ev("document.querySelectorAll('.set-row.sw')[1].disabled"))
await page('Shortcuts')
await b.sleep(250)
await b.shot(D + '/out/st-Shortcuts.png')
await page('About')
await b.sleep(250)
await b.shot(D + '/out/st-About.png')
await b.ev("document.querySelector('.about button').click()")
ok(
  'the author opens',
  (await calls()).some(c => c.do === 'open' && c.what === 'author'),
)
for (const [t, what] of [
  ['Report a problem', 'report'],
  ['Licenses', 'licenses'],
]) {
  await b.ev(
    `[...document.querySelectorAll('.set-row')].find(x=>x.textContent.startsWith('${t}')).querySelector('button').click()`,
  )
  ok(
    t + ' opens',
    (await calls()).some(c => c.do === 'open' && c.what === what),
  )
}
await b.shot(D + '/out/st-About.png')
const st = () => b.ev("document.querySelector('.set-row [role=status]').textContent"),
  btn = t => b.ev(`[...document.querySelectorAll('.set-row button')].find(x=>x.textContent==='${t}')?.click()`),
  up = async u => {
    await b.ev(`window.fake.set({update:${JSON.stringify(u)}})`)
    await b.sleep(60)
    return st()
  }
for (const [u, r] of [
  [{ is: 'failed', problem: 'offline' }, /reached/],
  [{ is: 'failed', problem: 'noRelease' }, /No release/],
  [{ is: 'failed', problem: 'signature' }, /genuine/],
  [{ is: 'failed', problem: 'other' }, /work/],
  [{ is: 'latest' }, /newest/],
  [{ is: 'downloading', version: '0.2.0', percent: null }, /Downloading 0.2.0/],
  [{ is: 'off' }, /installed app/],
  [{ is: 'idle' }, /Not checked/],
])
  ok('update ' + (u.problem ?? u.is), r.test(await up(u)))
await btn('Check')
await b.sleep(500)
ok('download shows progress', /40%/.test(await st()) && (await b.ev("!!document.querySelector('.load')")))
await b.shot(D + '/out/up-loading.png')
await b.sleep(700)
ok(
  'ready',
  /0.2.0 is ready/.test(await st()) &&
    /Update/.test(await b.ev("document.querySelector('[data-t=Settings]').textContent")),
)
await b.shot(D + '/out/up-ready.png')
ok('nothing installs by itself', !(await calls()).some(c => c.do === 'updateInstall'))
await page('General')
await b.key('Escape')
await b.sleep(300)
await b.shot(D + '/out/up-rail.png')
await b.ev("(()=>{const x=document.querySelector('[data-t=Settings]');x.focus();x.click()})()")
await b.sleep(300)
ok('the mark leads to the update', await b.ev("document.querySelector('.frame h2').textContent==='About'"))
await btn('Restart to update')
await b.sleep(60)
ok('installs when asked', (await calls()).some(c => c.do === 'updateInstall') && /Installing/.test(await st()))
await b.key('Escape')
await b.sleep(300)
ok(
  'Escape closes only the settings',
  !(await b.ev("document.querySelector('dialog').open")) &&
    (await b.ev("document.querySelector('.win').classList.contains('open')")),
)
ok('focus returns', await b.ev("document.activeElement.dataset.t==='Settings'"))
for (const [w, h] of [
  [640, 460],
  [1920, 1080],
]) {
  await go('s=live&blocked', w, h)
  await b.ev(
    "document.querySelector('[data-t=Settings]').click();window.fake.set({feed:'http://127.0.0.1:8481/0123456789abcdef0123456789abcdef'})",
  )
  for (const p of ['General', 'Connection', 'Shortcuts', 'About']) {
    await page(p)
    await b.sleep(200)
    const o = await b.ev(
      "[...document.querySelectorAll('.frame,.frame button,.page')].filter(n=>{const r=n.getBoundingClientRect();return r.left<0||r.right>innerWidth||n.scrollWidth>n.clientWidth+1}).map(n=>n.className||n.textContent)",
    )
    ok(`${p} fits ${w}`, !o.length, o.join())
    if (w === 640) await b.shot(D + `/out/ss-${p}.png`)
  }
}
ok(
  'all rail buttons fit at 640x460',
  (await go('s=live', 640, 460),
  await b.ev(
    "document.querySelector('[data-t=Settings]').getBoundingClientRect().bottom<=innerHeight&&document.querySelector('[data-t=Phones]').getBoundingClientRect().bottom<=document.querySelector('[data-t=Settings]').getBoundingClientRect().top",
  )),
)
for (const [w, h] of [
  [1180, 760],
  [640, 460],
]) {
  await go('s=waiting&blocked', w, h)
  await b.sleep(500)
  ok('blocked is explained', /Windows is blocking/.test(await b.ev("document.querySelector('.msg').textContent")))
  await b.shot(D + `/out/${w}-blocked.png`)
}
await b.ev("document.querySelector('.msg .main').click()")
await b.sleep(900)
ok('code follows once allowed', await b.ev("!!document.querySelector('.msg:not(.out) .qr')"))
await go('s=live&trayless')
await b.ev("document.querySelector('[data-t=Settings]').click()")
await b.sleep(300)
ok('without a tray there is nothing to choose', await b.ev('!' + sw('Keep running')))
for (const [w, h] of [
  [1180, 760],
  [640, 460],
]) {
  await go('s=live&closing', w, h)
  ok('closing asks', await b.ev("document.activeElement.textContent==='Keep running'"))
  await b.shot(D + `/out/${w}-closing.png`)
}
await b.ev("document.querySelector('.closing .btns button').click()")
await b.sleep(60)
ok(
  'and takes the answer',
  (await calls()).some(c => c.do === 'close' && c.keep === false) &&
    (await b.ev("!document.querySelector('.closing').open")),
)
ok('no script errors', !b.errors.length, b.errors.join('\n'))
console.log(`${n - bad}/${n}`)
b.close()
process.exit()
