// The longest values that can really happen (?long), at two sizes. Nothing may leave the window or lie under something else.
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
const go = async (q, w, h) => {
  await b.size(w, h)
  await b.send('Page.navigate', { url: 'http://localhost:5173/?' + q })
  await b.sleep(150)
  await b.until("document.querySelector('.win')&&window.fake")
  await b.sleep(300)
}
const wide = () =>
  b.ev(
    `[...document.querySelectorAll('.title .status,.dock,.dock *,.panel-body,.panel-body :not(input,svg *),.page,.page :not(code,svg *),.msg:not(.out),.pill')].filter(n=>{const r=n.getBoundingClientRect(),c=getComputedStyle(n);return r.width&&c.visibility!=='hidden'&&(r.right>innerWidth+1||n.scrollWidth>n.clientWidth+1&&c.display!=='inline'&&c.textOverflow!=='ellipsis'&&!n.matches('.dot'))}).map(n=>n.tagName+'.'+n.className+' '+n.textContent.slice(0,20)).join()`,
  )
for (const [w, h] of [
  [1180, 760],
  [640, 460],
]) {
  await go('s=live&long', w, h)
  for (const t of ['Camera', 'Quality', 'Phones', 'Webcam']) {
    await b.ev(
      `(()=>{const x=document.querySelector('[data-t=${t}]');if(x.getAttribute('aria-expanded')!=='true')x.click()})()`,
    )
    await b.sleep(450)
    const o = await wide()
    ok(`${t} fits ${w}`, !o, o)
    await b.shot(D + `/out/l-${w}-${t}.png`)
  }
  ok(
    `name leaves the window buttons free ${w}`,
    await b.ev(
      "document.querySelector('.status').getBoundingClientRect().right<=document.querySelector('.wbtns').getBoundingClientRect().left",
    ),
  )
  await b.ev("document.querySelector('[data-t=Settings]').click()")
  for (const p of ['General', 'Recording', 'Connection']) {
    await b.ev(`[...document.querySelectorAll('.frame nav button')].find(x=>x.textContent==='${p}').click()`)
    await b.sleep(250)
    const o = await wide()
    ok(`${p} fits ${w}`, !o, o)
  }
}
// closing the settings must not swallow the next click
await b.ev("document.querySelector('dialog').close()")
await b.sleep(40)
ok('app takes clicks while the settings fade', await b.ev("!document.elementFromPoint(320,200)?.closest('dialog')"))
// messages on a weak connection
await go('s=weak', 1180, 760)
const pill = () => b.ev("document.querySelector('.pill').textContent")
ok('weak connection is said', /Weak/.test(await pill()))
await b.ev("fake.set({capture:{recording:'off',seconds:0,folder:'',room:null,low:false,saved:'a.png',count:9}})")
await b.sleep(100)
ok('news shows on a weak connection too', (await pill()) === 'Snapshot saved')
await b.sleep(2800)
ok('then the warning returns', /Weak/.test(await pill()))
await b.ev("fake.go('live')")
await b.sleep(60)
ok(
  'text stays while it fades',
  /Weak/.test(await pill()) && !(await b.ev("document.querySelector('.pill').classList.contains('on')")),
)
ok('no script errors', !b.errors.length, b.errors.join('\n'))
console.log(`${n - bad}/${n}`)
b.close()
process.exit()
