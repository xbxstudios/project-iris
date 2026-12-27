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
const go = async (w = 1180, h = 760) => {
  await b.size(w, h)
  await b.send('Page.navigate', { url: 'http://localhost:5173/?s=live' })
  await b.sleep(150)
  await b.until("document.querySelector('.win')&&window.fake")
  await b.sleep(400)
}
const ALT = 1,
  CTRL = 2,
  SHIFT = 8
/** A key with its place on the keyboard, which `b.key` leaves out. */
const press = async (key, mods = 0, code = /^[a-z]$/i.test(key) ? 'Key' + key.toUpperCase() : key) => {
  const vk = { Escape: 27, Enter: 13, Tab: 9, F4: 115, F8: 119 }[key] ?? code.charCodeAt(code.length - 1)
  for (const type of ['rawKeyDown', 'keyUp'])
    await b.send('Input.dispatchKeyEvent', { type, key, code, windowsVirtualKeyCode: vk, modifiers: mods })
  await b.sleep(80)
}
const calls = what => b.ev(`window.fake.calls.filter(c=>c.do==='${what}').length`),
  saved = async () => {
    await b.sleep(350)
    return b.ev("JSON.stringify(JSON.parse(localStorage.getItem('prefs')).keys)")
  },
  row = t => `[...document.querySelectorAll('.page .set-row')].find(x=>x.textContent.startsWith('${t}'))`,
  text = t => b.ev(row(t) + '.innerText.replace(/\\s+/g," ").replaceAll(" + "," ")'),
  click = async x => {
    await b.ev(`(()=>{const x=${x};x.focus();x.click()})()`)
    await b.sleep(80)
  },
  chip = t => click(row(t) + ".querySelector('.chip')"),
  button = (t, name) =>
    click(`[...${row(t)}.querySelectorAll('button')].find(x=>(x.title||x.textContent)==='${name}')`),
  settings = async () => {
    await click("document.querySelector('[data-t=Settings]')")
    await click("[...document.querySelectorAll('.frame nav button')].find(x=>x.textContent==='Shortcuts')")
    await b.sleep(250)
  },
  isOpen = () => b.ev("document.querySelector('.settings').open"),
  close = async () => {
    await press('Escape')
    await b.sleep(250)
  }
const SHOT = 'Take a snapshot',
  REC = 'Start or stop recording'

await go()
await settings()
ok('starts with the known keys', (await text(REC)).trim().endsWith('R') && /1 – 9/.test(await text('Switch scenes')))
ok('nothing to reset yet', await b.ev("!document.querySelector('.soft.all')&&!document.querySelector('button.tiny')"))
await b.shot(D + '/out/keys.png')

await chip(SHOT)
ok('asks for a key', /Press a key/.test(await text(SHOT)))
await b.shot(D + '/out/keys-press.png')
await press('Enter')
ok('says that a key is no use', /can’t be used/.test(await text(SHOT)))
await press('F4', ALT)
ok('leaves Alt+F4 to the system', /can’t be used/.test(await text(SHOT)))
await press('Escape')
ok('Escape only stops asking', (await isOpen()) && !/Press a key/.test(await text(SHOT)))
ok('focus stays', await b.ev(`document.activeElement===${row(SHOT)}.querySelector('.chip')`))

await chip(SHOT)
await press('p', CTRL)
ok('takes the new key', /Ctrl P/.test(await text(SHOT)), await text(SHOT))
ok('saves only what changed', (await saved()) === '{"snapshot":"Ctrl P"}', await saved())
await close()
let shots = await calls('snapshot')
await press('s')
ok('the old key is free', (await calls('snapshot')) === shots)
await press('p', CTRL)
ok('the new one works', (await calls('snapshot')) === shots + 1)
ok(
  'the button names it',
  await b.ev(
    "(x=>x.title==='Snapshot (Ctrl+P)'&&x.getAttribute('aria-keyshortcuts')==='Control+P')(document.querySelector('[aria-label=Snapshot]'))",
  ),
)

// A key that is taken
await settings()
await chip(SHOT)
await press('r')
ok('the answer has the focus', await b.ev("document.activeElement.textContent==='Use here'"))
ok('says who has it', /R is used by recording/.test(await text(SHOT)), await text(SHOT))
await b.shot(D + '/out/keys-taken.png')
await press('Escape')
ok('Escape keeps both', (await isOpen()) && /Ctrl P/.test(await text(SHOT)) && /R/.test(await text(REC)))
await chip(SHOT)
await press('r')
await button(SHOT, 'Cancel')
ok('so does Cancel', (await saved()) === '{"snapshot":"Ctrl P"}')
await chip(SHOT)
await press('r')
await button(SHOT, 'Use here')
ok('moves it when told to', (await saved()) === '{"snapshot":"R","record":null}', await saved())
ok('the other one is off', /Off/.test(await text(REC)))
await button(REC, 'Reset')
ok('a reset asks too', /R is used by snapshot/.test(await text(REC)), await text(REC))
await button(REC, 'Use here')
await button(SHOT, 'Reset')
ok('both are back', (await saved()) === '{}', await saved())

// Off
await chip(REC)
await button(REC, 'Turn off')
ok('turns one off', (await saved()) === '{"record":null}')
await close()
const recs = await calls('record')
await press('r')
ok('and it stays quiet', (await calls('record')) === recs)

// Scenes and presets
await settings()
await click(`document.querySelectorAll('summary')[1]`)
await chip('2. Desk')
await press('F8')
ok(
  'one of nine can change',
  (await saved()) === '{"record":null,"preset2":"F8"}' && /Custom/.test(await text('Use presets')),
)
await b.sleep(200)
await b.ev("document.querySelectorAll('details')[1].scrollIntoView()")
await b.shot(D + '/out/keys-presets.png')
await go()
ok('stays after a restart', (await saved()) === '{"record":null,"preset2":"F8"}')
await press('F8')
ok('the preset comes', /Desk/.test(await b.ev("document.querySelector('.pill').textContent")))
await click("document.querySelector('[data-t=Presets]')")
await b.sleep(300)
ok(
  'the panel names its key',
  (await b.ev("[...document.querySelectorAll('.look kbd')].map(x=>x.textContent).join()")) === 'Alt 1,F8,Alt 3,Alt 4',
)
await settings()
await click("document.querySelector('.soft.all')")
ok('resets all', (await saved()) === '{}')

// Other keyboards. The place decides for digits and for other alphabets, the letter for the rest.
const reads = async (want, ...k) => {
  await chip(SHOT)
  await press(...k)
  const t = await text(SHOT)
  ok('reads ' + want, t.includes(want), t)
  await click("document.querySelector('.soft.all')")
}
await reads('Ctrl 5', '(', CTRL, 'Digit5') // French
await reads('Ctrl K', 'л', CTRL, 'KeyK') // Russian
await reads('Ö', 'ö', 0, 'Semicolon') // German
await reads('Ctrl Z', 'z', CTRL, 'KeyY')
await reads('Ctrl Shift K', 'K', CTRL | SHIFT, 'KeyK')
await reads('snapshot ?', '?', SHIFT, 'Slash')
await close()
shots = await calls('snapshot')
await press('ы', 0, 'KeyS')
ok('S works on a Russian keyboard', (await calls('snapshot')) === shots + 1)

// Typing
await click("document.querySelector('[data-t=Scenes]')")
await b.sleep(300)
await b.ev("[...document.querySelectorAll('.panel h2 button')][0].click()")
await b.until("document.querySelector('.edit input')")
await b.ev("document.querySelector('.edit input').focus()")
shots = await calls('snapshot')
await press('s')
ok('typing is not a shortcut', (await calls('snapshot')) === shots)

for (const [w, h] of [
  [1180, 760],
  [640, 460],
]) {
  await go(w, h)
  await settings()
  await b.ev("document.querySelectorAll('details').forEach(x=>(x.open=true))")
  await chip(SHOT)
  await press('5', ALT, 'Digit5')
  const o = await b.ev(
    "[...document.querySelectorAll('.page,.page .set-row,.page .set-row *:not(svg *)')].filter(n=>n.scrollWidth>n.clientWidth+1&&getComputedStyle(n).display!=='inline').map(n=>n.className||n.textContent)",
  )
  ok('fits ' + w, !o.length, o.join())
  await b.shot(D + `/out/${w}-keys-open.png`)
}
ok('no script errors', !b.errors.length, b.errors.join('\n'))
console.log(`${n - bad}/${n}`)
b.close()
process.exit()
