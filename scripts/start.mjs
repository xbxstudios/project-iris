// Opens the app that `pnpm app:build` made, and gives the terminal back.
import { spawn } from 'node:child_process'
import { existsSync } from 'node:fs'
import { fileURLToPath } from 'node:url'
const name = 'iris-desktop' + (process.platform === 'win32' ? '.exe' : '')
const app = fileURLToPath(new URL('../target/release/' + name, import.meta.url))
if (!existsSync(app)) {
  console.error('Iris is not built yet. Run pnpm app:build first.')
  process.exit(1)
}
spawn(app, { detached: true, stdio: 'ignore' }).unref()
