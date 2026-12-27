// The tray icon and the closed window, with tray.py as the desktop's tray. Linux only, and only with IRIS_TRAY=1.
import { spawn, spawnSync } from 'node:child_process'
import fs from 'node:fs'
import path from 'node:path'
import readline from 'node:readline'
import { start } from './app.mjs'

/** A desktop with a tray, until `end()`. */
function desktop() {
  const p = spawn(process.env.PYTHON || 'python3', [import.meta.dirname + '/tray.py'], {
      stdio: ['pipe', 'pipe', 'inherit'],
    }),
    lines = readline.createInterface({ input: p.stdout })[Symbol.asyncIterator]()
  return {
    async order(what) {
      p.stdin.write(what + '\n')
      return JSON.parse((await lines.next()).value)
    },
    end: () => p.kill(),
  }
}
export default async ({ ui, st, cmd, ok, sleep, app, data, port, shot }) => {
  const until = async (f, ms = 8000) => {
    const t = Date.now()
    while (Date.now() - t < ms) {
      if (await f()) return true
      await sleep(100)
    }
    return false
  }
  const visible = pid => spawnSync('xdotool', ['search', '--onlyvisible', '--pid', pid]).stdout.length > 0,
    close = u => u.ev("window.__TAURI_INTERNALS__.invoke('plugin:window|close',{label:'main'})"),
    dir = path.join(data, 'captures'),
    films = () => (fs.existsSync(dir) ? fs.readdirSync(dir).filter(f => f.endsWith('.mp4')) : [])
  ok('no tray at first', !(await st()).tray)
  let tray = desktop()
  ok('finds the tray', await until(async () => (await st()).tray))
  ok('icon is there', await until(async () => (await tray.order('labels'))?.length === 4))
  const labels = await tray.order('labels')
  ok('menu names the phone', labels[0].endsWith(' connected') && labels.includes('Quit Iris'), labels.join())

  await close(ui)
  ok('asks the first time', (await until(async () => (await st()).askClose)) && visible(app.pid))
  await sleep(400)
  shot('app-closing')
  await ui.ev("document.querySelector('.closing').dispatchEvent(new Event('cancel',{cancelable:true}))")
  ok('Esc goes back', (await until(async () => !(await st()).askClose)) && visible(app.pid))
  await close(ui)
  await until(() => ui.ev("document.querySelector('.closing').open"))
  await ui.ev("document.querySelector('.closing .main').click()")
  ok('hides', await until(() => !visible(app.pid)))
  await cmd({ do: 'record', on: true })
  ok('records while hidden', await until(async () => (await st()).capture.seconds >= 3))
  ok('menu says so', (await tray.order('labels'))[0] === 'Recording')
  const s = await st()
  ok('phone stays connected', ['live', 'weak'].includes(s.phase) && s.stats.fps > 0, JSON.stringify(s.stats))

  tray.end()
  ok('window returns when the tray is gone', await until(() => visible(app.pid), 12000))
  tray = desktop()
  await until(async () => (await st()).tray)
  await close(ui)
  ok('does not ask again', (await until(() => !visible(app.pid))) && !(await st()).askClose)
  await until(async () => (await tray.order('labels'))?.length === 4)
  await tray.order('click')
  ok('a click opens it', await until(() => visible(app.pid)))
  await sleep(700)
  ok('the video is back', shot('app-again').split(' ')[1].split(',')[1] > 80)
  await close(ui)
  await until(() => !visible(app.pid))
  await tray.order('menu Quit Iris')
  ok('quits from the menu', await until(() => app.gone(), 12000))
  ok('and saves the recording first', films().length === 1 && !films()[0].includes('.recording'), films().join())
  app.kill()

  const args = ['--background'],
    again = await start({ data, port, dbg: port + 1002, args }),
    st2 = () => again.ui.ev("window.__TAURI_INTERNALS__.invoke('state')")
  await again.ui.until('!!window.__TAURI_INTERNALS__')
  ok('quiet start: the phone returns', await until(async () => (await st2()).phase === 'live', 20000))
  ok('and no window', !visible(again.pid))
  await until(async () => (await tray.order('labels'))?.length === 4)
  await tray.order('menu Open Iris')
  ok('opens from the menu', await until(() => visible(again.pid)))
  tray.end()
  await until(async () => !(await st2()).tray, 12000)
  close(again.ui).catch(() => {})
  ok('without a tray, closing quits', await until(() => again.gone()))
  again.kill()

  const alone = await start({ data, port, dbg: port + 1003, args })
  await sleep(3000)
  ok('quiet start without a tray waits a moment', !visible(alone.pid))
  ok('then opens the window', await until(() => visible(alone.pid), 25000))
  alone.kill()
}
