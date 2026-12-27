// The version lives in Cargo.toml ([workspace.package]). The app, its installer and the updater all read it from there.
//   node scripts/version.mjs          prints it
//   node scripts/version.mjs 0.2.0    changes it, and Cargo.lock with it
import { execFileSync } from 'node:child_process'
import { readFileSync, writeFileSync } from 'node:fs'
const file = new URL('../Cargo.toml', import.meta.url), text = readFileSync(file, 'utf8')
const part = /(\[workspace\.package\][^[]*?^version = ")([^"]+)/m, now = text.match(part)?.[2], next = process.argv[2]
const fail = m => { console.error(m); process.exit(1) }
if (!now) fail('Cargo.toml has no [workspace.package] version')
if (!next) { console.log(now); process.exit() }
if (!/^\d+\.\d+\.\d+$/.test(next)) fail(`${next} is not a version like 0.2.0`)
const [a, b] = [now, next].map(v => v.split('.').map(Number)), i = a.findIndex((v, i) => v !== b[i])
// An app never updates to an older version, so such a release would reach nobody.
if (i < 0 || b[i] < a[i]) fail(`${next} is not newer than ${now}`)
writeFileSync(file, text.replace(part, `$1${next}`))
execFileSync('cargo', ['update', '--workspace', '--offline', '--quiet'], { cwd: new URL('..', import.meta.url), stdio: 'inherit' })
console.log(`${now} -> ${next}`)
