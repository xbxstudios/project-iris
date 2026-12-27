import { browser } from './cdp.mjs'
const b = await browser()
await b.send('Emulation.setDefaultBackgroundColorOverride', { color: { r: 0, g: 0, b: 0, a: 255 } })
await b.size(380, 740, 2)
await b.size(1180, 740, 2)
await b.send('Page.navigate', { url: 'http://localhost:5173/?s=live' })
await b.until("document.querySelector('.win')")
await b.sleep(500)
for (const t of ['Quality', 'Image', 'Presets', 'Phones', 'Webcam', 'Camera']) {
  await b.ev(
    `(()=>{const x=document.querySelector('[data-t=${t}]');if(x.getAttribute('aria-expanded')!=='true')x.click()})()`,
  )
  await b.sleep(700)
  await b
    .send('Page.captureScreenshot', { format: 'png', clip: { x: 0, y: 0, width: 380, height: 740, scale: 1 } })
    .then(async r =>
      (await import('fs')).writeFileSync(import.meta.dirname + '/out/p-' + t + '.png', Buffer.from(r.data, 'base64')),
    )
}
for (const w of ['missing', 'outdated', 'working', 'ready&used']) {
  await b.send('Page.navigate', { url: 'http://localhost:5173/?s=live&webcam=' + w })
  await b.until("document.querySelector('[data-t=Webcam]')")
  await b.sleep(400)
  await b.ev(
    "(()=>{const x=document.querySelector('[data-t=Webcam]');if(x.getAttribute('aria-expanded')!=='true')x.click()})()",
  )
  await b.sleep(600)
  await b
    .send('Page.captureScreenshot', { format: 'png', clip: { x: 0, y: 0, width: 380, height: 740, scale: 1 } })
    .then(async r =>
      (await import('fs')).writeFileSync(
        import.meta.dirname + '/out/w-' + w.split('&')[0] + '.png',
        Buffer.from(r.data, 'base64'),
      ),
    )
}
for (const [s, x, y, w, h] of [
  ['waiting', 300, 200, 640, 340],
  ['approval', 360, 240, 520, 340],
]) {
  await b.send('Page.navigate', { url: 'http://localhost:5173/?s=' + s })
  await b.until("document.querySelector('.msg')")
  await b.sleep(900)
  const r = await b.send('Page.captureScreenshot', { format: 'png', clip: { x, y, width: w, height: h, scale: 1 } })
  ;(await import('fs')).writeFileSync(import.meta.dirname + '/out/z-' + s + '.png', Buffer.from(r.data, 'base64'))
}
console.log(b.errors)
b.close()
