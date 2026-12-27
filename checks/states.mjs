import { browser } from './cdp.mjs'
const b = await browser(),
  dir = import.meta.dirname.replaceAll('\\', '/')
const states = [
  'live',
  'weak',
  'firstRun',
  'waiting',
  'waitingTailscale',
  'steps',
  'setTailscale',
  'setTrust',
  'approval',
  'connecting',
  'reconnecting',
  'background',
  'stopped',
  'denied',
  'cameraFailed',
  'error',
]
const bad = []
await b.send('Emulation.setDefaultBackgroundColorOverride', { color: { r: 0, g: 0, b: 0, a: 255 } })
for (const [w, h] of process.argv[2]
  ? [process.argv[2].split('x').map(Number)]
  : [
      [1180, 760],
      [640, 460],
      [1920, 1080],
    ]) {
  await b.size(w, h)
  for (const s of states) {
    await b.send('Page.navigate', { url: 'http://localhost:5173/?s=' + s })
    await b.until("document.querySelector('.win')&&!('x' in document.body.dataset)")
    await b.sleep(900)
    const r =
      await b.ev(`(()=>{const o=[];const W=innerWidth,H=innerHeight;for(const n of document.querySelectorAll('.msg h2,.msg button,.msg p,.rail button,.stats,.zooms,.qr,.panel-body *')){const q=n.getBoundingClientRect();if(!q.width||getComputedStyle(n).visibility==='hidden')continue;if(q.left<-1||q.right>W+1)o.push('off side: '+(n.textContent||n.className).slice(0,30))}
  for(const n of document.querySelectorAll('.panel-body,.msg'))if(n.scrollWidth>n.clientWidth+1)o.push('sideways scroll '+n.className);const m=document.querySelector('.msg:not(.out)');if(m&&m.scrollHeight>m.clientHeight+1)o.push('scrolls down by '+(m.scrollHeight-m.clientHeight));return o})()`)
    if (r.length) bad.push([w, s, ...r])
    if (w === 1180 || w === 640) await b.shot(`${dir}/out/${w}-${s}.png`)
  }
}
console.log(JSON.stringify(bad, null, 1))
console.log('errors', b.errors)
b.close()
