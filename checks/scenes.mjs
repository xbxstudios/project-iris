// Scenes: saving, switching with one key, changing, and a phone without the scene's lens.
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
await b.size(1180, 760, 2)
const go = async q => {
  await b.send('Page.navigate', { url: 'http://localhost:5173/?' + q })
  await b.sleep(150)
  await b.until("document.querySelector('.win')&&window.fake")
  await b.sleep(300)
}
const tab = async t => {
  await b.ev(
    `(()=>{const x=document.querySelector('[data-t=${t}]');if(x.getAttribute('aria-expanded')!=='true')x.click()})()`,
  )
  await b.sleep(300)
}
const press = t =>
    b
      .ev(`[...document.querySelectorAll('.panel button')].find(x=>x.textContent==='${t}').click()`)
      .then(() => b.sleep(120)),
  off = t => b.ev(`[...document.querySelectorAll('.panel button')].find(x=>x.textContent==='${t}').disabled`),
  slide = (label, v) =>
    b.ev(
      `(()=>{const i=document.querySelector('[aria-label="${label}"]');Object.getOwnPropertyDescriptor(HTMLInputElement.prototype,'value').set.call(i,${v});i.dispatchEvent(new Event('input',{bubbles:true}))})()`,
    ),
  look = () => b.ev('fake.look()'),
  want = () => b.ev('fake.state().want'),
  pill = () => b.ev("document.querySelector('.pill').textContent"),
  asked = () => b.ev("fake.calls.filter(c=>c.do==='camera').length"),
  chosen = () => b.ev("document.querySelector('.looks [aria-checked=true]')?.innerText.replace(/\\s+/g,' ').trim()"),
  type = async t => {
    await b.send('Input.insertText', { text: t })
    await b.key('Enter')
    await b.sleep(80)
  }

await go('s=live')
await tab('Scenes')
ok('says what scenes are', /Save the whole picture/.test(await b.ev("document.querySelector('.panel').innerText")))
await b.shot(D + '/out/scenes-empty.png')
// 1. the whole desk
await tab('Image')
await slide('Temperature', 12)
await tab('Scenes')
await press('Save current')
ok('name is ready to be typed', await b.ev("document.activeElement.className==='rename'"))
await type('Desk')
ok('scene gets its name', (await chosen()) === '1 Desk', await chosen())
ok('its picture is kept', await b.ev("document.querySelector('.scene img').naturalWidth===240"))
ok('nothing to save again', (await off('Save current')) && (await off('Update')))
// 2. the face, through another lens
await tab('Camera')
await b.ev("[...document.querySelectorAll('.lenses button')].at(-1).click()")
await b.sleep(80)
await slide('Lens zoom', 6)
await slide('Crop zoom', 2)
await b.ev("document.querySelector('[aria-label=Mirror]').click()")
await b.ev("document.querySelector('[aria-label=Rotate]').click()")
await b.ev("[...document.querySelectorAll('.seg button')].find(x=>x.textContent==='1:1').click()")
await tab('Scenes')
ok('a change can go into the scene or a new one', !(await off('Save current')) && !(await off('Update')))
await press('Save current')
// While typing a name, digits are text.
let before = await asked()
await b.key('1')
ok('digits in the name switch nothing', (await asked()) === before)
await type('Face')
ok(
  'the picture has the shape of the crop',
  await b.ev("(()=>{const i=document.querySelectorAll('.scene img')[1];return i.naturalWidth===i.naturalHeight})()"),
)
// 3. one key brings everything back
await b.key('1')
await b.sleep(120)
let l = await look(),
  w = await want()
ok(
  'key 1 brings the desk back',
  l.temperature === 12 &&
    l.zoom === 1 &&
    !l.mirror &&
    l.turns === 0 &&
    l.aspect === null &&
    w.lens === 'Auto' &&
    w.zoom === 1,
  JSON.stringify([l, w]),
)
ok('and says so', (await pill()) === 'Desk')
await b.key('2')
await b.sleep(120)
l = await look()
w = await want()
ok(
  'key 2 brings the face back',
  l.zoom === 2 && l.mirror && l.turns === 1 && l.aspect === 1 && w.lens === 'Telephoto' && w.zoom === 2,
  JSON.stringify([l, w]),
)
ok(
  'lens and zoom go in one request',
  await b.ev("(c=>c.lens==='Telephoto'&&c.zoom===2)(fake.calls.filter(c=>c.do==='camera').at(-1))"),
)
ok('the name is not selected again', await b.ev("document.activeElement.className!=='rename'"))
ok('it is chosen and unchanged', (await chosen()) === '2 Face' && (await off('Update')))
await b.sleep(250)
await b.shot(D + '/out/scenes.png')
before = await asked()
await b.key('3')
ok('a free key does nothing', (await asked()) === before && (await chosen()) === '2 Face')
await b.key('4', 1)
await b.sleep(80)
ok('Alt and a number still choose a preset', (await look()).contrast === 22 && (await look()).zoom === 2)
// 4. update, and after a restart
await press('Update')
ok('update takes the color over', await off('Update'))
await b.key('1')
await b.key('2')
await b.sleep(400)
ok('and it stays', (await look()).contrast === 22)
await go('s=live')
await tab('Scenes')
ok('scenes stay after a restart', (await b.ev("document.querySelectorAll('.scene').length")) === 2)
await tab('Presets')
ok('presets are all there', (await b.ev("document.querySelectorAll('.looks button').length")) === 4)
// 5. another phone: other ids, no telephoto
await tab('Scenes')
await b.ev(
  "(()=>{const s=fake.state(),l=(id,kind,factor,front=false)=>({id,label:{auto:'Auto',wide:'Main',front:'Front'}[kind],kind,factor,front});fake.set({want:{...s.want,lens:'x2',zoom:1},camera:{...s.camera,lens:'x2',zoom:1,lenses:[l('x1','auto',1),l('x2','wide',1),l('x3','front',1,true)]}})})()",
)
await b.sleep(100)
await b.key('1')
await b.sleep(80)
ok(
  'the same kind of lens is found under another id',
  (await want()).lens === 'x1' && (await pill()) === 'Desk',
  JSON.stringify([await want(), await pill()]),
)
await b.key('2')
await b.sleep(80)
w = await want()
ok('a missing lens is replaced by the closest, at the same size', w.lens === 'x1' && w.zoom === 6, JSON.stringify(w))
ok('and named', (await pill()) === 'Face, with Auto instead of Telephoto', await pill())
ok(
  'also in the panel',
  /No Telephoto on this phone, using Auto/.test(await b.ev("document.querySelector('.edit').innerText")),
)
ok('which is not a change', await off('Update'))
await b.shot(D + '/out/scenes-missing.png')
await tab('Image')
await slide('Brightness', 9)
await tab('Scenes')
await press('Update')
await b.sleep(350)
ok(
  'updating the color there keeps the scene its lens',
  await b.ev(
    "(x=>x.lens.kind==='telephoto'&&x.zoom===2&&x.look.brightness===9)(JSON.parse(localStorage.prefs).scenes[1])",
  ),
)
await b.ev('fake.set({camera:{...fake.state().camera,lenses:[]}})')
await b.sleep(100)
await b.key('1')
await b.sleep(80)
ok('works on a phone that names no lenses', (await look()).temperature === 12)
// 6. no picture, no switching
await b.ev("fake.go('background')")
await b.sleep(100)
before = await b.ev('JSON.stringify(fake.look())')
await b.key('2')
await b.sleep(80)
ok(
  'off without video',
  (await b.ev('JSON.stringify(fake.look())')) === before,
  before + (await b.ev('JSON.stringify(fake.look())+document.querySelector(".win").className')),
)
await b.ev("fake.go('live')")
// The lens gives no picture, but the phone is there: the way back to another lens must stay open.
await b.sleep(300)
await b.ev("fake.go('stalled')")
await b.sleep(100)
ok('panel stays without a picture', await b.ev("document.querySelector('.win').classList.contains('open')"))
await b.key('2')
await b.sleep(80)
ok('keys work while a lens gives no picture', (await want()).lens === 'Telephoto')
await b.ev("fake.go('reconnecting')")
await b.sleep(100)
before = await asked()
await b.key('1')
await b.sleep(80)
ok('but not while the phone is gone', (await asked()) === before)
await b.ev("fake.go('live')")
// 7. deleting asks
await b.sleep(300)
await press('Delete')
ok('deleting asks first', (await b.ev("document.querySelectorAll('.scene').length")) === 2)
await press('Delete scene')
ok('then deletes', (await b.ev("document.querySelectorAll('.scene').length")) === 1)
// 8. many long names in the smallest window
await b.ev(
  "(()=>{const p=JSON.parse(localStorage.prefs),x=p.scenes[0],names=['Schreibtisch mit Aleksandra Wiśniewska','J','Whiteboard','撮影ブース','Bartholomews-Produktaufnahmen-von-oben','A','B','C','D','E'];p.scenes=names.map((name,i)=>({...x,id:'i'+i,name,picture:i%3?x.picture:null}));p.scene='i0';p.tab='Scenes';localStorage.prefs=JSON.stringify(p)})()",
)
await b.size(640, 460, 2)
await go('s=live&long')
ok(
  'all tabs fit in the smallest window',
  await b.ev(
    "(()=>{const r=[...document.querySelectorAll('.rail button')].map(x=>x.getBoundingClientRect());return r.at(-1).bottom<=innerHeight&&r.every((x,i)=>!i||x.top>=r[i-1].bottom)})()",
  ),
)
ok(
  'long names stay inside',
  await b.ev(
    "(()=>{const p=document.querySelector('.panel-body');return p.scrollWidth<=p.clientWidth&&[...p.querySelectorAll('*')].every(x=>x.getBoundingClientRect().right<=p.getBoundingClientRect().right+1)})()",
  ),
)
ok('only nine have a key', (await b.ev("document.querySelectorAll('.scene kbd').length")) === 9)
await b.shot(D + '/out/scenes-small.png')
ok('no script errors', !b.errors.length, b.errors.join('\n'))
console.log(`${n - bad}/${n}`)
b.close()
process.exit()
