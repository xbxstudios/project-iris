import { browser } from './cdp.mjs'
const b = await browser(),
  dir = import.meta.dirname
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
await b.size(1180, 760)
const go = async s => {
  await b.send('Page.navigate', { url: 'http://localhost:5173/?s=' + s })
  await b.sleep(150)
  await b.until("document.querySelector('.win')&&window.fake")
  await b.sleep(300)
}
const at = s =>
  b.ev(
    `(()=>{const r=document.querySelector(${JSON.stringify(s)}).getBoundingClientRect();return{x:r.x+r.width/2,y:r.y+r.height/2,w:r.width,h:r.height,l:r.left,t:r.top}})()`,
  )
const click = async s => {
  const p = await at(s)
  await b.mouse('mouseMoved', p.x, p.y)
  await b.mouse('mousePressed', p.x, p.y, 'left')
  await b.mouse('mouseReleased', p.x, p.y, 'left')
}
const open = () => b.ev("document.querySelector('.win').classList.contains('open')"),
  look = () => b.ev('window.fake.look()'),
  place = () => b.ev("window.fake.calls.filter(c=>c.do==='place').at(-1)")
await go('live')
ok('panel starts open', await open())
// 1. framing box
await b.ev(
  "(()=>{const i=document.querySelector('.vz input');Object.getOwnPropertyDescriptor(HTMLInputElement.prototype,'value').set.call(i,2);i.dispatchEvent(new Event('input',{bubbles:true}))})()",
)
await b.sleep(80)
ok('crop zoom reaches the picture', (await look()).zoom === 2)
let p = await at('.pad')
await b.mouse('mouseMoved', p.x, p.y)
await b.mouse('mousePressed', p.x, p.y, 'left')
await b.mouse('mouseMoved', p.x + p.w / 8, p.y, 'left')
await b.sleep(50)
let l = await look()
ok('box follows the pointer exactly', Math.abs(l.x - 0.5) < 0.02 && Math.abs(l.y) < 0.02, JSON.stringify(l))
const box = await at('.pad i')
ok('outline moved by the same distance', Math.abs(box.x - (p.x + p.w / 8)) < 1.5, box.x - p.x)
await b.mouse('mouseMoved', p.x + 900, p.y + 900, 'left')
await b.sleep(50)
l = await look()
ok('stops at the edges', l.x === 1 && l.y === 1)
await b.mouse('mouseReleased', p.x, p.y, 'left')
await b.shot(dir + '/out/framing.png')
await b.ev("document.querySelector('.pad').focus()")
await b.key('ArrowLeft')
await b.sleep(40)
ok('arrow keys move it', Math.abs((await look()).x - 0.9) < 0.001)
await b.key('Escape')
await b.sleep(40)
ok('Escape closes the panel', !(await open()))
ok('focus goes to its rail button', await b.ev("document.activeElement.dataset.t==='Camera'"))
ok('keyboard close does not glide', (await place()).glide === false)
// 2. remembered
await b.sleep(400)
await go('live')
ok('stays closed after a restart', !(await open()))
ok('framing remembered', (await look()).zoom === 2)
await click('[data-t=Image]')
await b.sleep(400)
ok('opens with a glide', (await open()) && (await b.ev("window.fake.calls.filter(c=>c.do==='place').some(c=>c.glide)")))
await go('live')
ok(
  'stays open on the same panel after a restart',
  (await open()) && (await b.ev("document.querySelector('.panel h2').textContent.startsWith('Image')")),
)
// 3. shortcuts on hover
await b.mouse('mouseMoved', 700, 300)
await b.sleep(60)
p = await at('[data-t=Presets]')
await b.mouse('mouseMoved', p.x, p.y)
await b.sleep(150)
const tip = () => b.ev("getComputedStyle(document.querySelector('.tip')).visibility")
ok('hint waits a moment', (await tip()) === 'hidden')
await b.sleep(600)
ok('hint appears', (await tip()) === 'visible')
ok(
  'hint lists the shortcuts',
  /Desk\s*Alt 2/.test(await b.ev("document.querySelector('.tip').innerText.replace(/\\n/g,' ')")),
)
await b.shot(dir + '/out/tip.png')
await b.mouse('mouseMoved', 800, 300)
await b.sleep(300)
ok('hint leaves', (await tip()) === 'hidden')
await b.key('4', 1)
await b.sleep(60)
l = await look()
ok('Alt+4 applies the preset', l.contrast === 22 && l.saturation === 18 && l.zoom === 2, JSON.stringify(l))
await click('[data-t=Presets]')
await b.sleep(500)
ok(
  'matching preset is marked',
  await b.ev("document.querySelector('.looks [aria-checked=true]').innerText.includes('Punchy')"),
)
await b.shot(dir + '/out/presets.png')
await click('[data-t=Image]')
await b.sleep(300)
await b.ev(
  "(()=>{const i=document.querySelector('.sl input');Object.getOwnPropertyDescriptor(HTMLInputElement.prototype,'value').set.call(i,33);i.dispatchEvent(new Event('input',{bubbles:true}))})()",
)
await click('[data-t=Presets]')
await b.sleep(300)
await b.ev("document.querySelector('.panel h2 button').click()")
await b.sleep(100)
ok(
  'saves an own preset',
  await b.ev(
    "document.querySelectorAll('.looks button').length===5&&document.querySelector('.looks [aria-checked=true]').innerText.includes('Preset 1')",
  ),
)
ok('its name can be typed at once', await b.ev("document.activeElement.matches('.edit .rename')"))
await b.send('Input.insertText', { text: 'Window' })
await b.key('Enter')
await b.sleep(80)
ok('and is kept', await b.ev("document.querySelector('.looks [aria-checked=true]').innerText.includes('Window')"))
await b.key('1', 1)
await b.key('5', 1)
await b.sleep(80)
ok('its shortcut works', (await look()).brightness === 33)
await b.ev("document.querySelector('.edit .btns button').click()")
await b.sleep(80)
ok('deleting asks first', await b.ev("document.querySelectorAll('.looks button').length===5"))
await b.ev("document.querySelector('.edit .danger').click()")
await b.sleep(80)
ok('and can be deleted', await b.ev("document.querySelectorAll('.looks button').length===4"))
// problems
const pill = "document.querySelector('.stage .pill.on')?.textContent"
await b.ev("fake.set({problem:'The disk is full.'})")
await b.sleep(80)
ok('a problem is told', (await b.ev(pill)) === 'The disk is full.')
await b.sleep(3000)
await b.ev("fake.set({phase:'background'})")
await b.sleep(80)
await b.ev("fake.set({phase:'live'})")
await b.sleep(80)
ok('but not again when the phone comes back', !(await b.ev(pill)))
await b.ev('fake.set({problem:null})')
await b.sleep(80)
await b.ev("fake.set({problem:'The disk is full.'})")
await b.sleep(80)
ok('and again when it happens again', (await b.ev(pill)) === 'The disk is full.')
await b.ev('fake.set({problem:null})')
// rapid use and phases
for (let i = 0; i < 9; i++) {
  await click('[data-t=Quality]')
  await b.sleep(30)
}
await b.sleep(700)
ok(
  'settles after rapid clicks',
  await b.ev(
    "(()=>{const o=document.querySelector('.win').classList.contains('open'),l=document.querySelector('.stage').getBoundingClientRect().left;return l===(o?356:72)})()",
  ),
)
await b.size(1700, 900)
await b.sleep(150)
p = await place()
const f = await at('.fit')
ok(
  'video and page agree on the place',
  Math.abs(p.x - f.l) <= 1 && Math.abs(p.w - f.w) <= 1 && Math.abs(p.y - f.t) <= 1,
  JSON.stringify([p, f]),
)
ok('resizing does not glide', !p.glide)
// Upright and sideways: as large as the space allows, in the middle, and the zoom buttons in the middle of it.
for (const [name, picture] of [
  ['upright', [1080, 1920]],
  ['sideways', [1920, 1080]],
])
  for (const [w, h] of [
    [1920, 1032],
    [640, 460],
  ])
    for (const open of [false, true]) {
      await b.size(w, h)
      await b.ev(
        `(()=>{fake.set({picture:${JSON.stringify(picture)}});const x=document.querySelector('[data-t=Phones]');if((x.getAttribute('aria-expanded')==='true')!==${open})x.click()})()`,
      )
      await b.sleep(500)
      const [v, s, z, d] = [await place(), await at('.stage'), await at('.zooms'), await b.ev('devicePixelRatio')]
      const mid = (v.x + v.w / 2) / d
      ok(
        `${name} video fills ${w} × ${h}${open ? ' beside a panel' : ''}`,
        Math.abs(v.w / v.h - picture[0] / picture[1]) < 0.02 &&
          Math.min(s.w - v.w / d, s.h - v.h / d) < 1.5 &&
          Math.abs(mid - s.l - s.w / 2) < 1.5 &&
          Math.abs(z.l + z.w / 2 - mid) < 1.5,
        JSON.stringify([v, s, z]),
      )
      ok(
        'the backdrop ends with the preview section',
        [s.l, s.t, s.l + s.w, s.t + s.h].every((x, i) => Math.abs(v.stage[i] / d - x) < 1),
        JSON.stringify([v.stage, s]),
      )
      if (picture[0] < picture[1])
        ok(
          'the size reads upright',
          (await b.ev("document.querySelector('.stats').textContent")).startsWith('1080 × 1920'),
        )
    }
await b.size(1700, 900)
await b.ev("document.querySelector('[data-t=Phones][aria-expanded=true]')?.click()")
await b.sleep(500)
for (const s of ['reconnecting', 'live', 'background', 'approval', 'live'])
  (await b.ev(`window.fake.go('${s}')`), await b.sleep(20))
await b.sleep(700)
ok('no old message stays behind', await b.ev("document.querySelectorAll('.msg').length===0"))
await b.ev("window.fake.go('approval')")
await b.sleep(500)
ok('one message at a time', await b.ev("document.querySelectorAll('.msg').length===1"))
ok(
  'controls are off without video',
  await b.ev("document.querySelector('[data-t=Camera]').disabled&&!document.querySelector('[data-t=Phones]').disabled"),
)
await b.ev("window.fake.go('live')")
await click('[data-t=Phones]')
await b.sleep(400)
await b.ev("[...document.querySelectorAll('.phones button')].at(-1).click()")
await b.sleep(60)
ok(
  'removing asks first',
  await b.ev("document.querySelector('.phones .danger')&&!window.fake.calls.some(c=>c.do==='revoke')"),
)
await b.shot(dir + '/out/phones.png')
await b.ev("document.querySelector('.phones .danger').click()")
await b.sleep(60)
ok('then removes', await b.ev("window.fake.calls.some(c=>c.do==='revoke')"))
// The panel, the background and the numbers below move as one, also when the way is cut short.
const spots = JSON.parse(
  await b.ev(`(async()=>{
    const at=q=>document.querySelector(q).getBoundingClientRect().left,tab=document.querySelector('[data-t=Phones]'),all=[]
    const see=()=>all.push([at('.panel'),at('.back > .screen'),at('.stats')])
    see()
    for(const ms of [90,90,450]){tab.click();see();await new Promise(r=>setTimeout(r,ms));see()}
    return JSON.stringify(all)
  })()`),
)
const apart = i => Math.max(...spots.map(x => Math.abs(x[i] - x[0] - (spots[0][i] - spots[0][0]))))
ok('the panel and the picture move as one', apart(1) < 1 && apart(2) < 1, JSON.stringify(spots))
ok(
  'a click on the way does not jump',
  [0, 2, 4].every(i => Math.abs(spots[i][0] - spots[i + 1][0]) < 12),
  JSON.stringify(spots),
)
ok('the panel ends closed', spots.at(-1)[0] < spots[0][0] - 280, JSON.stringify(spots))
// A still mouse leaves only the video, and every reason to keep the controls counts.
await b.send('Page.navigate', { url: 'http://localhost:5173/?s=live' })
await b.sleep(200)
await b.until("window.fake&&document.querySelector('.win')")
await b.ev("document.querySelector('.rail [aria-expanded=true]')?.click()")
const still = () => b.ev("document.querySelector('.win').classList.contains('still')")
const seen = q => b.ev(`getComputedStyle(document.querySelector('${q}')).opacity==='1'`)
await b.mouse('mouseMoved', 700, 300)
await b.sleep(1500)
ok('controls stay at first', !(await still()))
await b.sleep(2400)
ok(
  'a still mouse hides them',
  (await still()) && !(await seen('.rail')) && !(await seen('.title')) && !(await seen('.rec')),
)
await b.ev("fake.set({capture:{...fake.state().capture,recording:'on',seconds:5}})")
await b.sleep(600)
ok('a recording stays visible', (await still()) && (await seen('.rec')) && !(await seen('.rail')))
await b.mouse('mouseMoved', 720, 310)
await b.sleep(300)
ok('a move brings them back', !(await still()) && (await seen('.rail')))
const tab = await at('[data-t=Camera]')
await b.mouse('mouseMoved', tab.x, tab.y)
await b.sleep(3700)
ok('resting on a control keeps them', !(await still()))
await b.mouse('mouseMoved', 700, 300)
await b.key('Tab')
await b.sleep(3700)
ok('the keyboard on a control keeps them', !(await still()))
await click('[data-t=Quality]')
await b.mouse('mouseMoved', 700, 300)
await b.sleep(3700)
ok('an open panel keeps them', !(await still()))
ok('no script errors', !b.errors.length, b.errors.join('\n'))
console.log(`${n - bad}/${n}`)
b.close()
process.exit()
