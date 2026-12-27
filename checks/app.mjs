// Starts the real app with its own data folder and gives a handle on its page. Edge's debugging port on Windows,
// WebKit's own driver on Linux (package webkit2gtk-driver), which needs a display such as xvfb-run gives.
import { spawn, execFileSync } from 'node:child_process'
import fs from 'node:fs'
import { page } from './cdp.mjs'
const D = import.meta.dirname,
  linux = process.platform === 'linux',
  sleep = ms => new Promise(r => setTimeout(r, ms))
export const EXE = process.env.EXE || D + '/../target/debug/iris-desktop' + (linux ? '' : '.exe')
export const list = async p => {
  for (let i = 0; i < 150; i++) {
    try {
      const t = (await (await fetch(`http://127.0.0.1:${p}/json`)).json()).find(
        x => x.type === 'page' && x.url !== 'about:blank' && !x.url.startsWith('edge'),
      )
      if (t) return t
    } catch {}
    await sleep(100)
  }
  throw Error('no page on ' + p)
}

/** `dbg` is a free port. `gone()` tells whether the app has ended, `kill()` ends it without a goodbye. */
export async function start({ data, port, dbg, stdio = 'ignore', args = [] }) {
  const env = { ...process.env, IRIS_DATA: data, IRIS_LOOPBACK_PORT: String(port) }
  if (!linux) {
    let over = false
    const p = spawn(EXE, args, {
      env: { ...env, IRIS_WEBVIEW_ARGS: `--remote-debugging-port=${dbg}` },
      stdio: ['ignore', stdio, stdio],
    })
    p.on('exit', () => (over = true))
    return {
      pid: p.pid,
      ui: await page((await list(dbg)).webSocketDebuggerUrl),
      gone: () => over,
      kill: () => p.kill(),
    }
  }
  const driver = spawn('WebKitWebDriver', ['--port=' + dbg], {
      env: { ...env, TAURI_WEBVIEW_AUTOMATION: 'true' },
      stdio: ['ignore', stdio, stdio],
    }),
    call = async (p, b) => {
      const v = (
        await (
          await fetch(`http://127.0.0.1:${dbg}/session${p}`, {
            method: 'POST',
            headers: { 'content-type': 'application/json' },
            body: JSON.stringify(b),
          })
        ).json()
      ).value
      if (v?.error) throw Error(v.message || v.error)
      return v
    }
  for (let i = 0; i < 50; i++) {
    try {
      await fetch(`http://127.0.0.1:${dbg}/status`)
      break
    } catch {
      await sleep(100)
    }
  }
  const { sessionId } = await call('', {
    capabilities: { alwaysMatch: { 'webkitgtk:browserOptions': { binary: fs.realpathSync(EXE), args } } },
  })
  const pid = +execFileSync('pgrep', ['-P', driver.pid, '-f', 'iris-desktop']).toString().split('\n')[0],
    gone = () => {
      try {
        return /^State:\s+Z/m.test(fs.readFileSync(`/proc/${pid}/status`, 'utf8'))
      } catch {
        return true
      }
    }
  // The page's own rules forbid eval, so expressions are put into the script itself.
  const isValue = x => {
      try {
        new Function(`return(${x}\n)`)
        return true
      } catch {
        return false
      }
    },
    ev = x => call(`/${sessionId}/execute/sync`, { script: isValue(x) ? `return(${x}\n)` : x, args: [] })
  const until = async (x, ms = 20000) => {
    const t = Date.now()
    while (Date.now() - t < ms) {
      if (await ev(`!!(${x})`).catch(() => 0)) return true
      await sleep(60)
    }
    throw Error('timeout: ' + x)
  }
  await until("location.href.startsWith('tauri')&&document.body")
  await ev(
    "window.checkErrors=[];addEventListener('error',e=>checkErrors.push(e.message));addEventListener('unhandledrejection',e=>checkErrors.push(String(e.reason)))",
  )
  return {
    pid,
    ui: {
      ev,
      until,
      get errors() {
        return this.seen ?? []
      },
      async collect() {
        this.seen = await ev('checkErrors').catch(() => [])
      },
    },
    gone,
    kill() {
      try {
        process.kill(pid, 'SIGKILL')
      } catch {}
      driver.kill()
    },
  }
}

/** Pictures the app's own window and gives the colors at five points: twice the video, the footer, the sidebar and the
 * backdrop below a sideways video. */
export function shot(pid, file) {
  if (!linux)
    return execFileSync('powershell.exe', [
      '-NoProfile',
      '-ExecutionPolicy',
      'Bypass',
      '-File',
      D + '/shot.ps1',
      '-ProcId',
      pid,
      '-Out',
      file,
    ])
      .toString()
      .trim()
  const id = execFileSync('xdotool', ['search', '--onlyvisible', '--pid', pid]).toString().trim().split('\n').at(-1)
  execFileSync('import', ['-window', id, file])
  return [
    [0.68, 0.35],
    [0.5, 0.3],
    [0.68, 0.97],
    [0.025, 0.75],
    [0.68, 0.93],
  ]
    .map(([x, y]) =>
      execFileSync('convert', [
        file,
        '-format',
        `%[fx:int(255*p{w*${x},h*${y}}.r)],%[fx:int(255*p{w*${x},h*${y}}.g)],%[fx:int(255*p{w*${x},h*${y}}.b)]`,
        'info:',
      ]).toString(),
    )
    .join(' ')
}
