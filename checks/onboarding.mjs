// The way from the first start to the first picture, on the simulated phone: every screen, in both ways to connect.
import fs from 'node:fs'
import { browser } from './cdp.mjs'
const b = await browser(),
  D = import.meta.dirname
fs.mkdirSync(D + '/out', { recursive: true })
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
const go = async (s, w = 1180, h = 760) => {
  await b.size(w, h)
  await b.send('Page.navigate', { url: 'http://localhost:5173/?s=' + s })
  await b.sleep(150)
  await b.until("document.querySelector('.win')&&window.fake")
  await b.ev('delete document.documentElement.dataset.instant')
}
const forget = () => b.ev("localStorage.removeItem('prefs')")
const text = () => b.ev("document.querySelector('.msg:not(.out)')?.innerText??''"),
  solo = () => b.ev("document.querySelector('.win').classList.contains('solo')"),
  press = t =>
    b.ev(
      `(()=>{const x=[...document.querySelectorAll('.msg:not(.out) button,.offer button')].find(x=>x.innerText.includes(${JSON.stringify(t)})&&!x.closest('[inert]'));if(!x)throw Error('no button ${t}');x.click()})()`,
    ),
  sent = c => b.ev(`window.fake.calls.some(x=>x.do==='${c}')`),
  ts = t => b.ev(`window.fake.set({tailscale:${JSON.stringify(t)}})`),
  ticks = () => b.ev("[...document.querySelectorAll('.walk li')].map(x=>x.className||'-').join()"),
  shot = f => b.shot(`${D}/out/${f}.png`)
const name = 'my-pc.example.ts.net',
  code = {
    url: 'https://my-pc.example.ts.net:8443/pair/0123456789abcdef',
    qr: '<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 8 8"><path d="M0 0h3v3H0z"/></svg>',
    via: 'tailscale',
    expires: 0,
  }

// 1. at home
await go('firstRun')
await forget()
await go('firstRun')
await b.sleep(1200)
ok('starts with the doors', /At home[\s\S]*Anywhere/.test(await text()))
ok('says that the name gets public', /public in certificate logs/.test(await text()))
ok('no controls yet', (await solo()) && (await b.ev("document.querySelector('.rail').inert")))
await shot('w-doors')
await press('At home')
await b.sleep(250)
await shot('w-doors-code')
await b.sleep(900)
ok('one code', /Scan with your phone/.test(await text()) && (await b.ev("!!document.querySelector('.tile .qr')")))
await shot('w-code')
await press('Change')
await b.sleep(300)
ok('back to the doors', /Anywhere/.test(await text()))
await press('At home')
await b.ev('window.fake.set({steps:{...window.fake.state().steps,opened:true}})')
await b.sleep(900)
ok('the phone leads', /Continue on your phone/.test(await text()))
await shot('w-wait')
await press('Show the code')
await b.sleep(300)
ok('the code can come back', /Scan with/.test(await text()))
await go('setTrust')
await press('Do it by hand')
await b.sleep(300)
ok('by hand', /Certificate Trust Settings/.test(await text()))
await press('Done')
await b.sleep(300)
ok('then the code for pairing', (await sent('certificateSteps')) && /Scan with/.test(await text()))
await go('setNumber')
await b.sleep(700)
await shot('w-number')
ok('number', /Same number on the iPhone\?/.test(await text()))
await press('Reject')
await b.sleep(300)
ok('rejecting shows a code again', /Scan with/.test(await text()))
await go('setNumber')
await press('Allow')
await b.sleep(300)
ok('then the camera', (await sent('decide')) && /Continue on/.test(await text()))
await b.sleep(600)
await b.ev("window.fake.go('live');window.fake.set({webcam:{status:'missing',inUse:false,problem:null,name:'Iris'}})")
await b.sleep(250)
await shot('w-open')
await b.sleep(1200)
ok('picture alone with one offer', (await solo()) && (await b.ev("document.querySelectorAll('.offer').length===1")))
await shot('w-offer')
await press('Set up webcam')
await b.until("document.querySelector('.offer').innerText.includes('Choose Iris')")
await b.ev("window.fake.set({webcam:{status:'ready',inUse:true,problem:null,name:'Iris'}})")
await b.sleep(400)
ok('sees the call', await b.ev("document.querySelector('.offer').innerText.includes('in your call')"))
await b.ev('delete document.documentElement.dataset.instant')
await press('Done')
await b.sleep(900)
ok('then the whole app', !(await solo()) && (await b.ev("!document.querySelector('.offer,.hole')")))
ok('the picture glides there', await b.ev("window.fake.calls.filter(c=>c.do==='place').at(-1).glide"))
await shot('w-app')
await b.sleep(300)
await go('live')
ok('not again after a restart', !(await solo()))
await go('setScan')
ok('someone who knows the app keeps the controls', !(await solo()) && /Scan with/.test(await text()))

// 2. anywhere
await go('firstRun')
await b.sleep(300)
await press('Anywhere')
await b.sleep(900)
ok('guide starts at this PC', (await ticks()) === 'now,-,-', await ticks())
await shot('w-guide1')
await press('Get Tailscale')
await b.sleep(200)
ok('opens the download', await b.ev("window.fake.calls.some(c=>c.do==='open'&&c.what==='tailscaleDownload')"))
ok('and waits', /Waiting for Tailscale/.test(await text()))
await ts({ state: 'signedOut' })
await b.sleep(100)
ok('asks to log in', /log in/i.test(await text()))
await ts({ state: 'noHttps', name, phone: false })
await b.sleep(1000)
ok('this PC ticks itself off', (await ticks()) === 'done,now,-', await ticks())
await shot('w-guide2')
const store = () => b.ev("document.querySelector('.tile .qr').getAttribute('aria-label')")
ok('the App Store first', /App Store/.test(await store()), await store())
await press('Android')
await b.sleep(200)
ok('and the Play Store for Android', /Play Store/.test(await store()), await store())
await shot('w-guide2-android')
await press('iPhone')
await press('It’s connected')
await b.sleep(500)
ok('the phone can be ticked by hand', (await ticks()) === 'done,done,now', await ticks())
await shot('w-guide3')
await ts({ state: 'ready', name, ip: '100.64.0.20', phone: true })
await b.sleep(400)
ok('waits for the certificate', /Getting the certificate/.test(await text()))
await b.ev(`window.fake.set({code:${JSON.stringify(code)}})`)
await b.sleep(500)
ok('ready is seen for a moment', /Tailscale is ready/.test(await text()))
await shot('w-guide4')
await b.sleep(1900)
ok('then the code', /Keep Tailscale on/.test(await text()), await text())
await ts({ state: 'ready', name, ip: '100.64.0.20', phone: false })
await b.sleep(300)
ok('a sleeping phone does not bring the guide back', /Keep Tailscale on/.test(await text()))
await press('Change')
await b.sleep(200)
await b.ev(
  `window.fake.set({phase:'waiting',prefer:'tailscale',useTailscale:true,tailscale:{state:'ready',name:'x',ip:'100.64.0.20',phone:true},code:${JSON.stringify(code)}})`,
)
await b.sleep(400)
ok('no guide when all is there', /Keep Tailscale on/.test(await text()), await text())

// 3. again, from the settings, with a phone that is already paired
const setting = t =>
    b.ev(`[...document.querySelectorAll('.settings .card button')].find(x=>x.textContent==='${t}').click()`),
  settings = () => b.ev("document.querySelector('[data-t=Settings]').click()"),
  prefs = () => b.ev("JSON.parse(localStorage.getItem('prefs'))")
await b.ev(
  "localStorage.setItem('prefs',JSON.stringify({...JSON.parse(localStorage.getItem('prefs')),welcomed:true,keys:{record:'G'}}))",
)
await b.send('Page.navigate', { url: 'about:blank' })
await go('live')
await settings()
await b.sleep(200)
await setting('Start again')
await b.sleep(600)
ok(
  'starts again',
  (await solo()) && /Anywhere/.test(await text()) && !(await b.ev("document.querySelector('dialog').open")),
)
await shot('w-again')
await press('Cancel')
await b.sleep(400)
ok('and back', !(await solo()) && (await b.ev("window.fake.state().phase==='live'&&!document.querySelector('.offer')")))
await settings()
await b.sleep(200)
await setting('Start again')
await b.sleep(300)
await press('At home')
await b.sleep(400)
ok('the code comes although a phone is paired', (await solo()) && /Scan with/.test(await text()))
await press('Change')
await b.sleep(300)
ok('and leads back to the doors', /Cancel/.test(await text()))
await press('At home')
await b.sleep(200)
await b.ev("window.fake.go('live')")
await b.sleep(900)
ok('the picture ends it', (await solo()) && (await b.ev("!!document.querySelector('.offer')")))
await press('Done')
await b.sleep(500)
ok('everything saved is still there', !(await solo()) && (await prefs()).keys.record === 'G')
await settings()
await b.sleep(200)
await setting('Reset')
await b.sleep(100)
await setting('Reset Iris')
await b.sleep(700)
const p = await prefs()
ok(
  'reset forgets it',
  (await solo()) && /Anywhere/.test(await text()) && !p.keys.record && !p.welcomed,
  JSON.stringify(p),
)
ok('and there is no way back', !/Cancel/.test(await text()))

// 4. every screen fits
for (const [w, h] of [
  [1180, 760],
  [640, 460],
])
  for (const s of [
    'firstRun',
    'setTailscale',
    'setPhone',
    'setHttps',
    'setScan',
    'setTrust',
    'setNumber',
    'setCamera',
  ]) {
    await forget()
    await b.send('Page.navigate', { url: 'about:blank' })
    await go('firstRun', w, h)
    await b.ev(`window.fake.go('${s}')`)
    await b.sleep(1000)
    const o = await b.ev(
      "(()=>{const m=document.querySelector('.msg:not(.out)');return[m.scrollHeight-m.clientHeight,m.scrollWidth-m.clientWidth,...[...m.querySelectorAll('button,h2,p')].map(x=>x.getBoundingClientRect()).filter(r=>r.width&&(r.left<0||r.right>innerWidth)).map(()=>1)]})()",
    )
    ok(`${s} fits ${w}`, o[0] <= 1 && o[1] <= 1 && o.length === 2, o.join())
    if (w === 640) await shot('w-640-' + s)
  }

// 5. less movement
await b.send('Emulation.setEmulatedMedia', { features: [{ name: 'prefers-reduced-motion', value: 'reduce' }] })
await go('firstRun')
await b.sleep(300)
await press('At home')
await b.sleep(250)
ok(
  'reduced motion moves nothing',
  await b.ev(
    "document.getAnimations().every(a=>!(a.effect.getKeyframes().some(k=>k.transform&&k.transform!=='none'))||a.playState==='finished')",
  ),
)
ok('no script errors', !b.errors.length, b.errors.join('\n'))
console.log(`${n - bad}/${n}`)
b.close()
process.exit()
