// Writes latest.json, the file installed apps read to find an update.
//   node scripts/latest.mjs <installer.exe> <download address> <version> <output>
// The installer's signature must lie beside it as <installer.exe>.sig.
import { readFileSync, writeFileSync } from 'node:fs'
const [exe, url, version, out] = process.argv.slice(2)
if (!out) {
  console.error('usage: latest.mjs <installer> <address> <version> <output>')
  process.exit(1)
}
const signature = readFileSync(exe + '.sig', 'utf8').trim()
// Everyone on a release with an empty signature would be stuck without updates.
if (signature.length < 100) {
  console.error('the signature is missing')
  process.exit(1)
}
writeFileSync(
  out,
  JSON.stringify(
    { version, pub_date: new Date().toISOString(), platforms: { 'windows-x86_64': { signature, url } } },
    null,
    2,
  ),
)
