// Checks the version. It lives in Cargo.toml ([workspace.package]): the app, its installer and the updater read it from
// there. release-please raises it there and for our crates in Cargo.lock, so both must agree.
//   node scripts/version.mjs                 prints it
//   node scripts/version.mjs --tag v0.2.0    also fails unless it is the tag's
import { readFileSync } from 'node:fs'
const read = f => readFileSync(new URL('../' + f, import.meta.url), 'utf8').replaceAll('\r', '')
const fail = m => {
  console.error(m)
  process.exit(1)
}
const version = read('Cargo.toml').match(/\[workspace\.package\][^[]*?^version = "([^"]+)/m)?.[1]
if (!/^\d+\.\d+\.\d+$/.test(version ?? ''))
  fail(`Cargo.toml has no version like 0.2.0 in [workspace.package]: ${version}`)
const crates = [...read('Cargo.lock').matchAll(/^name = "(iris-[^"]+)"\nversion = "([^"]+)"/gm)]
if (!crates.length) fail('Cargo.lock has none of our crates')
for (const [, name, v] of crates)
  if (v !== version)
    fail(`${name} is ${v} in Cargo.lock, but Cargo.toml says ${version}. Run cargo update --workspace.`)
// A new crate has to be added there too, or its version stays behind at the next release.
const config = read('release-please-config.json')
for (const [, name] of crates)
  if (!config.includes(`'${name}'`)) fail(`${name} is missing in release-please-config.json`)
const at = process.argv.indexOf('--tag')
if (at > 0 && process.argv[at + 1] !== 'v' + version)
  fail(`the tag is ${process.argv[at + 1]}, but Cargo.toml says ${version}`)
console.log(version)
