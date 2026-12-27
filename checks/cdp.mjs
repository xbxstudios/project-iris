import { spawn } from 'node:child_process'
import fs from 'node:fs'
import os from 'node:os'
import path from 'node:path'
// Any Chromium works. As root on Linux it only starts without its sandbox.
export const EDGE =
    process.env.EDGE ||
    (process.platform === 'win32' ? 'C:/Program Files (x86)/Microsoft/Edge/Application/msedge.exe' : 'google-chrome'),
  MORE = process.getuid?.() === 0 ? ['--no-sandbox'] : []
export async function browser(w = 1180, h = 760) {
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), 'iris-ui-'))
  const p = spawn(
    EDGE,
    [
      '--headless=new',
      ...MORE,
      '--no-first-run',
      // Without a mouse attached, Chromium on Linux says that nothing can hover.
      '--blink-settings=primaryHoverType=2,availableHoverTypes=2,primaryPointerType=4,availablePointerTypes=4',
      '--remote-debugging-port=0',
      '--user-data-dir=' + dir,
      `--window-size=${w},${h}`,
      'about:blank',
    ],
    { stdio: 'ignore' },
  )
  let port
  for (let i = 0; i < 350 && !port; i++) {
    await new Promise(r => setTimeout(r, 100))
    try {
      port = fs.readFileSync(path.join(dir, 'DevToolsActivePort'), 'utf8').split('\n')[0]
    } catch {}
  }
  const t = (await (await fetch(`http://127.0.0.1:${port}/json`)).json()).find(x => x.type === 'page')
  return {
    ...(await page(t.webSocketDebuggerUrl)),
    close() {
      try {
        p.kill()
      } catch {}
    },
  }
}
export async function page(url) {
  const ws = new WebSocket(url)
  await new Promise(r => (ws.onopen = r))
  let id = 0
  const wait = new Map(),
    errors = []
  ws.onmessage = e => {
    const m = JSON.parse(e.data)
    if (m.id) {
      const [a, b] = wait.get(m.id)
      wait.delete(m.id)
      m.error ? b(Error(m.error.message)) : a(m.result)
    } else if (m.method === 'Runtime.exceptionThrown')
      errors.push(m.params.exceptionDetails.exception?.description || m.params.exceptionDetails.text)
    else if (m.method === 'Runtime.consoleAPICalled' && m.params.type === 'error')
      errors.push(m.params.args.map(a => a.value || a.description).join(' '))
  }
  const send = (method, params = {}) =>
    new Promise((a, b) => {
      wait.set(++id, [a, b])
      ws.send(JSON.stringify({ id, method, params }))
    })
  await send('Runtime.enable')
  await send('Page.enable')
  const ev = async x => {
    const r = await send('Runtime.evaluate', { expression: x, awaitPromise: true, returnByValue: true })
    if (r.exceptionDetails) throw Error(r.exceptionDetails.exception?.description || r.exceptionDetails.text)
    return r.result.value
  }
  return {
    send,
    ev,
    errors,
    sleep: ms => new Promise(r => setTimeout(r, ms)),
    size: (w, h, s = 1) =>
      send('Emulation.setDeviceMetricsOverride', { width: w, height: h, deviceScaleFactor: s, mobile: false }),
    shot: async f =>
      fs.writeFileSync(f, Buffer.from((await send('Page.captureScreenshot', { format: 'png' })).data, 'base64')),
    key: async (k, mods = 0) => {
      const code =
        k.length === 1
          ? k.toUpperCase().charCodeAt(0)
          : { Escape: 27, ArrowRight: 39, ArrowLeft: 37, ArrowDown: 40, ArrowUp: 38, Tab: 9, Enter: 13 }[k]
      for (const type of ['rawKeyDown', 'keyUp'])
        await send('Input.dispatchKeyEvent', { type, key: k, windowsVirtualKeyCode: code, modifiers: mods })
    },
    mouse: (type, x, y, b = 'none') =>
      send('Input.dispatchMouseEvent', { type, x, y, button: b, buttons: b === 'left' ? 1 : 0, clickCount: 1 }),
    until: async (x, ms = 20000) => {
      const t = Date.now()
      while (Date.now() - t < ms) {
        if (await ev(`!!(${x})`).catch(() => 0)) return true
        await new Promise(r => setTimeout(r, 60))
      }
      throw Error('timeout: ' + x)
    },
  }
}
