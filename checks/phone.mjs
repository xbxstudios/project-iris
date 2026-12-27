import { browser } from './cdp.mjs'
import fs from 'fs'
import http from 'http'
const P = import.meta.dirname + '/../apps/phone/',
  D = import.meta.dirname
const mock = `
const LENS=[['Front Camera','user',1],['Back Triple Camera','environment',.5],['Back Dual Wide Camera','environment',.5],['Back Ultra Wide Camera','environment',1],['Back Dual Camera','environment',1],['Back Camera','environment',1],['Back Telephoto Camera','environment',1]].map(([label,f,min],i)=>({kind:'videoinput',deviceId:'d'+i,label,getCapabilities:()=>({facingMode:[f]}),f,min}));
HTMLMediaElement.prototype.canPlayType=()=>'';window.asked=[];window.sent=[];window.delay=60;Object.defineProperty(screen,'width',{value:430});Object.defineProperty(screen,'height',{value:932});
const cv=document.createElement('canvas');cv.width=360;cv.height=640;const g=cv.getContext("2d");g.scale(1/3,1/3);let hue=0,zz=1;setInterval(()=>{const a=g.createLinearGradient(0,0,1080,1920);a.addColorStop(0,'#3a4a6a');a.addColorStop(1,'#c08a6a');g.fillStyle=a;g.fillRect(0,0,1080,1920);g.fillStyle='#e8c8a8';g.beginPath();g.arc(540,820,210*zz,0,7);g.fill();g.fillStyle='#2a3550';g.fillRect(540-330*zz,1060,660*zz,900)},100);
const open=d=>{const s=cv.captureStream(30),t=s.getVideoTracks()[0];let set={deviceId:d.deviceId,zoom:1,torch:false,whiteBalanceMode:'continuous',width:1080,height:1920,frameRate:30};asked.push('open '+d.label);zz=1;
 t.getSettings=()=>({...set});t.getCapabilities=()=>({zoom:{min:d.min,max:10},torch:d.f==='user'?undefined:true,whiteBalanceMode:['manual','continuous']});t.applyConstraints=async c=>{const x=c.advanced[0];asked.push(JSON.stringify(x));await new Promise(r=>setTimeout(r,delay));Object.assign(set,x);if(x.zoom)zz=x.zoom};return s};
Object.defineProperty(navigator,'mediaDevices',{value:{enumerateDevices:async()=>LENS,getUserMedia:async c=>{const v=c.video;await new Promise(r=>setTimeout(r,150));return open(LENS.find(l=>l.deviceId===v.deviceId?.exact)||LENS[5])}}});
window.WebSocket=class{constructor(){this.readyState=0;window.sock=this;setTimeout(()=>{this.readyState=1;this.onopen();this.onmessage({data:JSON.stringify({t:'welcome',want:{mode:'call',width:1920,height:1080,fps:30,lens:null,zoom:null,torch:false,whiteBalanceLocked:false,startKbps:6000,maxKbps:12000}})})},50)}send(m){sent.push(JSON.parse(m))}close(){this.readyState=3}};
Object.defineProperty(navigator,'permissions',{value:{query:async()=>({state:'prompt'})}});
`
const html = fs
  .readFileSync(P + 'index.html', 'utf8')
  .replace('/*{{CSS}}*/', () => fs.readFileSync(P + 'phone.css', 'utf8'))
  .replace('/*{{JS}}*/', () => mock + fs.readFileSync(P + 'dist/phone.js', 'utf8'))
  .replaceAll('{{APP}}', 'Iris')
  .replaceAll('{{NONCE}}', 'x')
const setupPage = fs
  .readFileSync(P + 'setup.html', 'utf8')
  .replace('/*{{CSS}}*/', () => fs.readFileSync(P + 'phone.css', 'utf8'))
  .replace('/*{{JS}}*/', () => {
    const js = fs.readFileSync(P + 'setup.js', 'utf8')
    return (
      'window.trusts=false;window.fetch=async()=>{if(!trusts)throw 0};' +
      js +
      ';go=()=>{window.went=(window.went||0)+1;leaving=true}'
    )
  })
  .replaceAll('{{APP}}', 'Iris')
  .replaceAll('{{NONCE}}', 'x')
  .replaceAll('{{NAME}}', 'Iris Local CA 1A2B3C')
  .replaceAll('{{HTTPS}}', '192.168.1.20:8443')
let downloads = 0,
  allowed = false
let standalone = false,
  cookie = true,
  claims = 0,
  gone = false
const srv = http
  .createServer((q, r) => {
    if (gone) return q.socket.destroy()
    r.setHeader('content-type', 'text/html')
    if (q.url === '/install') {
      r.writeHead(303, { location: '/home/abc123' })
      return r.end()
    }
    if (q.url === '/worker.js') {
      r.setHeader('content-type', 'text/javascript')
      return r.end(fs.readFileSync(P + 'worker.js', 'utf8').replaceAll('{{APP}}', 'Iris'))
    }
    if (q.url === '/api/v1/install') {
      claims++
      const good = q.headers.authorization === 'Pair abc123' && !cookie
      cookie = true
      r.statusCode = good ? 204 : 403
      return r.end()
    }
    if (q.url.endsWith('icon.png')) {
      r.setHeader('content-type', 'image/png')
      return r.end(fs.readFileSync(P + 'icon.png'))
    }
    if (q.url.startsWith('/api/v1/pair')) {
      if (q.method === 'POST') return r.end('{"digits":"4821"}')
      if (allowed) return r.end('{"state":"approved"}')
      return
    }
    if (q.url.startsWith('/start/')) return r.end(setupPage)
    if (q.url.startsWith('/ca/')) {
      downloads++
      r.setHeader('content-disposition', 'attachment; filename="local-ca.cer"')
      return r.end('x')
    }
    r.end(
      html
        .replace('{{HOME}}', q.url.startsWith('/home/') ? (cookie ? 'known' : 'claim') : '')
        .replace('{{ICON}}', q.url.startsWith('/home/') ? q.url + '/icon.png' : 'data:,')
        .replace(
          '"use strict";',
          () => `"use strict";Object.defineProperty(navigator,'standalone',{value:${standalone}});`,
        ),
    )
  })
  .listen(0)
const url = 'http://localhost:' + srv.address().port
const b = await browser()
let n = 0,
  bad = 0
const ok = (t, v, x = '') => {
  n++
  if (!v) bad++
  console.log(v ? 'ok  ' : 'FAIL', t, x)
}
await b.size(430, 932, 2)
await b.send('Emulation.setTouchEmulationEnabled', { enabled: true, maxTouchPoints: 2 })
await b.send('Page.navigate', { url: url + '/pair/ab12' })
await b.until("document.querySelectorAll('.digits b').length===4")
await b.sleep(700)
await b.shot(D + '/out/m-pair.png')
const way = () => b.ev("[...document.querySelectorAll('#way i')].map(x=>x.className||'-').join()")
ok('two parts through Tailscale', (await way()) === 'now,-', await way())
await b.send('Page.navigate', { url: url + '/pair/ab13#guided' })
await b.until("document.querySelectorAll('.digits b').length===4")
ok('three parts at home, one is done', (await way()) === 'done,now,-', await way())
allowed = true
await b.send('Page.navigate', { url: url + '/pair/ab14#guided' })
await b.until("document.querySelector('#title').textContent==='Last step: your camera'")
ok('the camera is the last part', (await way()) === 'done,done,now', await way())
await b.sleep(600)
await b.shot(D + '/out/m-last.png')
allowed = false
// the first page at home, before the iPhone trusts the PC
const fits = () =>
  b.ev(
    "(()=>{const c=document.querySelector('#card');return c.scrollHeight<=c.clientHeight+1&&c.scrollWidth<=c.clientWidth})()",
  )
await b.send('Page.setDownloadBehavior', { behavior: 'deny' })
await b.send('Page.navigate', { url: url + '/start/ab12' })
await b.until('/Scan the code again/.test(document.body.innerText)')
ok('no way on without the code', await b.ev("document.querySelector('#go').hidden"))
await b.send('Page.navigate', { url: url + '/start/ab12?#cd34' })
await b.until("document.querySelector('#title').textContent==='Trust your PC once'")
await b.sleep(400)
await b.shot(D + '/out/m-trust.png')
await b.ev("document.querySelector('#go').click()")
await b.until('/Certificate Trust Settings/.test(document.body.innerText)')
await b.sleep(500)
ok('offers the certificate', downloads === 1, downloads)
await b.shot(D + '/out/m-settings.png')
for (const [w, h] of [
  [430, 932],
  [320, 568],
]) {
  await b.size(w, h, 2)
  await b.sleep(100)
  ok(`certificate steps fit ${w}`, await fits())
}
await b.size(430, 932, 2)
await b.ev("document.querySelector('#go').click()")
await b.until('/yet/.test(document.body.innerText)')
ok(
  'says that it is not trusted yet, and offers a way past the check',
  await b.ev("!window.went&&document.querySelector('#more').textContent==='Open anyway'"),
)
await b.send('Page.reload')
await b.until("document.querySelector('#title')")
await b.sleep(300)
ok('a reload keeps the place', await b.ev("!document.querySelector('#steps').hidden"))
await b.ev('trusts=true')
await b.sleep(3300)
ok('goes on by itself, once', await b.ev('window.went===1'))
await b.send('Page.navigate', { url })
await b.sleep(500)
await b.shot(D + '/out/m-start.png')
await b.ev("document.querySelector('#go').click()")
await b.until("document.body.dataset.view==='live'")
await b.sleep(500)
await b.shot(D + '/out/m-live.png')
const L = await b.ev("lenses.map(l=>[l.kind,l.label,l.factor,l.front].join('/'))")
ok(
  'lenses named and without duplicates',
  L.join() ===
    'auto/Auto/1/false,ultraWide/Ultra wide/0.5/false,wide/Main/1/false,telephoto/Telephoto/3/false,front/Front/1/true',
  L.join(),
)
ok('starts on the camera that has every lens', await b.ev("lensNow().kind==='auto'"))
const steps = () =>
  b.ev(
    "[...document.querySelectorAll('#zooms button')].map(x=>x.textContent+(x.getAttribute('aria-checked')==='true'?'*':'')).join(' ')",
  )
ok('zoom buttons', (await steps()) === '.5 1×* 2 3 5', await steps())
// zoom from the PC: only zoom is asked, and only the newest target counts
await b.ev('asked.length=0;sent.length=0;0')
await b.ev("(()=>{for(let i=0;i<30;i++)sock.onmessage({data:JSON.stringify({...want,t:'want',zoom:1+i/10})})})()")
await b.sleep(400)
const a = await b.ev('asked')
ok(
  '30 fast zoom steps become few requests',
  a.length <= 3 && a.at(-1) === '{"zoom":3.9}' && a.every(x => x.startsWith('{"zoom"')),
  a.join(' '),
)
ok('PC zoom is not reported as a phone choice', await b.ev('sent.every(m=>!m.chosenHere)'))
ok('button shows the exact value', (await steps()).includes('3.9×*'), await steps())
await b.ev("asked.length=0;sent.length=0;document.querySelectorAll('#zooms button')[2].click()")
const t = Date.now()
await b.until('sent.some(m=>m.chosenHere&&m.zoom===2)')
ok('zoom button reaches the PC', true, Date.now() - t + ' ms')
ok('one request', await b.ev('asked.length===1'))
// torch, sheet, lens, flip
await b.ev("document.querySelector('#torch').click()")
await b.sleep(120)
ok(
  'torch',
  await b.ev(
    "asked.at(-1)==='{\"torch\":true}'&&document.querySelector('#torch').getAttribute('aria-pressed')==='true'",
  ),
)
await b.shot(D + '/out/m-torch.png')
await b.ev("document.querySelector('#lens').click()")
await b.sleep(600)
await b.shot(D + '/out/m-sheet.png')
ok(
  'sheet groups back and front',
  (await b.ev("[...document.querySelectorAll('#sheet h2')].map(h=>h.textContent).join()")) ===
    'Back camera,Front camera',
)
await b.ev("[...document.querySelectorAll('#sheet .tiles button')].find(x=>/3×/.test(x.textContent)).click()")
await b.sleep(500)
ok('telephoto opens', (await b.ev("lensNow().kind==='telephoto'")) && !(await b.ev("'busy' in document.body.dataset")))
ok('its zoom starts at 3×', (await steps()) === '3×* 5', await steps())
ok('sheet closed', await b.ev("document.querySelector('#sheet').inert"))
await b.ev("document.querySelector('#flip').click()")
await b.sleep(500)
ok(
  'flip to front, mirrored',
  await b.ev("lensNow().front&&document.querySelector('#video').classList.contains('mirror')"),
)
ok('no torch on the front', await b.ev("document.querySelector('#torch').hidden"))
await b.shot(D + '/out/m-front.png')
await b.ev("document.querySelector('#flip').click()")
await b.sleep(500)
ok(
  'flip back returns to the same lens',
  await b.ev("lensNow().kind==='telephoto'&&!document.querySelector('#video').classList.contains('mirror')"),
)
ok('PC is told', await b.ev("sent.at(-1).chosenHere&&sent.at(-1).lens==='d6'"))
// pinch
const touch = (type, pts) =>
  b.send('Input.dispatchTouchEvent', { type, touchPoints: pts.map(([x, y], id) => ({ x, y, id })) })
await touch('touchStart', [[200, 400]])
await touch('touchStart', [
  [200, 400],
  [230, 400],
])
for (let i = 1; i <= 6; i++)
  await touch('touchMove', [
    [200 - i * 5, 400],
    [230 + i * 5, 400],
  ])
await touch('touchEnd', [])
await b.sleep(300)
ok(
  'pinch zooms by the finger distance',
  Math.abs((await b.ev('track.getSettings().zoom')) - 3) < 0.05,
  await b.ev('track.getSettings().zoom'),
)
// swiping the sheet away
const shut = () => b.ev("document.querySelector('#sheet').inert"),
  swipe = async (y, steps, rest = 0) => {
    await b.ev("document.querySelector('#lens').click()")
    await b.sleep(500)
    await touch('touchStart', [[215, y]])
    for (const s of steps) {
      await touch('touchMove', [[215, y + s]])
      await b.sleep(16)
    }
    await b.sleep(rest)
  }
const lens0 = await b.ev('lensNow().id')
await swipe(620, [10, 25, 40], 120)
ok(
  'the sheet follows the finger',
  await b.ev("Math.abs(new DOMMatrix(getComputedStyle(document.querySelector('#sheet')).transform).m42-30)<1"),
)
await touch('touchEnd', [])
await b.sleep(500)
ok(
  'a short, slow swipe goes back',
  !(await shut()) && (await b.ev("document.querySelector('#sheet').getBoundingClientRect().bottom<=innerHeight+1")),
)
await b.ev('sheet(false)')
await b.sleep(350)
await swipe(620, [60, 140, 220, 280], 120)
await touch('touchEnd', [])
await b.sleep(80)
ok('a long swipe closes', await shut())
await b.sleep(400)
await swipe(620, [15, 40, 80])
await touch('touchEnd', [])
await b.sleep(80)
ok('a flick closes', await shut())
ok('swiping over a lens does not choose it', (await b.ev('lensNow().id')) === lens0)
await b.sleep(400)
// buttons stay the same while the zoom changes under the finger
ok(
  'zoom keeps its buttons',
  await b.ev(
    "(()=>{const x=document.querySelector('#zooms button');sock.onmessage({data:JSON.stringify({...want,t:'want',zoom:2.5})});draw();return x===document.querySelector('#zooms button')})()",
  ),
)
// names in the phone's language
await b.ev(
  "lenses=lenses.map((l,i)=>l.front?l:{...l,kind:'other',factor:null,label:['Rückseitige Triple-Kamera','Rückseitige Ultra-Weitwinkelkamera','Rückkamera','Rückseitige Telekamera'][i%4]});draw();sheet(true)",
)
for (const w of [430, 375, 320]) {
  await b.size(w, 700, 2)
  await b.sleep(450)
  ok(
    `long lens names fit ${w}`,
    await b.ev(
      "[...document.querySelectorAll('.tiles button')].every(x=>x.getBoundingClientRect().right<=innerWidth-19&&x.scrollWidth<=x.clientWidth)",
    ),
  )
}
await b.shot(D + '/out/m-long.png')
await b.ev('sheet(false)')
await b.sleep(350)
// sizes: nothing may leave the screen
for (const [w, h, i] of [
  [375, 667, 'small'],
  [320, 568, 'tiny'],
  [932, 430, 'wide'],
  [667, 375, 'smallwide'],
]) {
  await b.size(w, h, 2)
  await b.sleep(250)
  const o = await b.ev(
    "[...document.querySelectorAll('footer button,header .pill,#torch')].filter(n=>{const r=n.getBoundingClientRect();return r.width&&(r.left<0||r.top<0||r.right>innerWidth||r.bottom>innerHeight)}).map(n=>n.id||n.textContent)",
  )
  ok(`live fits ${w}x${h}`, !o.length, o.join())
  await b.shot(D + `/out/m-${i}.png`)
}
await b.size(320, 568, 2)
await b.ev("document.querySelector('#stop').click()")
await b.sleep(500)
ok('stop', await b.ev("document.body.dataset.view==='start'&&sent.some(m=>m.status==='stopped')"))
ok(
  'start fits a small phone',
  await b.ev(
    "(()=>{const c=document.querySelector('#card');return c.scrollHeight<=c.clientHeight+1&&document.querySelector('.mark').getBoundingClientRect().top>60})()",
  ),
)
await b.shot(D + '/out/m-stopped.png')
await b.size(430, 932, 2)
const T = "document.querySelector('#title').textContent"
await b.send('Page.navigate', { url })
await b.until("document.querySelector('#more')&&!document.querySelector('#more').hidden")
await b.sleep(300)
await b.shot(D + '/out/m-start.png')
await b.ev("document.querySelector('#more').click()")
await b.until("location.pathname==='/home/abc123'")
await b.sleep(500)
ok(
  'install guide',
  (await b.ev(T)) === 'Add to Home Screen' &&
    !(await b.ev("document.querySelector('#steps').hidden")) &&
    (await b.ev("document.querySelector('#go').hidden")),
)
ok('icon loads', await b.ev("fetch(document.querySelector('link[rel=apple-touch-icon]').href).then(r=>r.ok)"))
await b.shot(D + '/out/m-guide.png')
await b.size(320, 568, 2)
await b.sleep(200)
ok(
  'guide fits a small phone',
  await b.ev(
    "(()=>{const c=document.querySelector('#card');return c.scrollHeight<=c.clientHeight+1&&document.querySelector('#title').getBoundingClientRect().top>56})()",
  ),
)
await b.shot(D + '/out/m-guidesmall.png')
await b.size(667, 375, 2)
await b.sleep(200)
ok(
  'guide can be reached sideways',
  await b.ev(
    "(()=>{const c=document.querySelector('#card'),t=document.querySelector('#title');c.scrollTop=0;const top=t.getBoundingClientRect().top>=0;c.scrollTop=9999;const end=document.querySelector('#more').getBoundingClientRect().bottom<=innerHeight;return top&&end})()",
  ),
)
await b.shot(D + '/out/m-guidewide.png')
await b.size(430, 932, 2)
cookie = false
await b.send('Page.navigate', { url: url + '/home/abc123?' })
await b.until(T + "==='Open this from the Home Screen'")
ok('a browser cannot use up the link', claims === 0)
standalone = true
await b.send('Page.navigate', { url: url + '/home/abc123' })
await b.until(T + "==='Use this iPhone as a camera'")
ok('app claims its key once', claims === 1)
ok('no install button inside the app', await b.ev("document.querySelector('#more').hidden"))
await b.until('navigator.serviceWorker.controller')
await b.send('Page.navigate', { url: url + '/home/abc123' })
await b.until(T + "==='Use this iPhone as a camera'")
ok('next launch goes straight in', claims === 1)
const E0 = b.errors.length
gone = true
await b.send('Page.navigate', { url: url + '/home/abc123' })
await b.until('/reach your PC/.test(document.body.innerText)')
await b.sleep(300)
ok('PC off: clear message', true)
await b.shot(D + '/out/m-offline.png')
gone = false
await b.until("document.querySelector('#title')&&" + T + "==='Use this iPhone as a camera'")
ok('PC back: opens by itself', true)
b.errors.length = E0
ok('no script errors', !b.errors.length, b.errors.join('\n'))
console.log(`${n - bad}/${n}`)
b.close()
srv.close()
process.exit()
