// Writes apps/desktop/src-tauri/licenses.txt: every library that ends up in Iris on Windows or Linux, with its license.
// The app contains the file and shows it under Settings, About.
//   node scripts/licenses.mjs            writes it again, needed after a library was added or updated
//   node scripts/licenses.mjs --check    only fails if that is due
import { execFileSync } from 'node:child_process'
import { existsSync, readdirSync, readFileSync, realpathSync, writeFileSync } from 'node:fs'
import { createRequire } from 'node:module'
import path from 'node:path'
import { fileURLToPath } from 'node:url'

const root = fileURLToPath(new URL('../', import.meta.url)),
  OUT = root + 'apps/desktop/src-tauri/licenses.txt',
  read = f =>
    readFileSync(f, 'utf8')
      .replace(/^\uFEFF/, '')
      .replaceAll('\r', ''),
  extra = f => read(root + 'scripts/licenses/' + f)
/** What the packages leave out, taken from their authors' own sites. */
const MISSING = {
  MIT: extra('MIT.txt'),
  'Apache-2.0': extra('Apache-2.0.txt'),
  'BSD-3-Clause': extra('BSD-3-Clause.txt'),
  'MPL-2.0': extra('MPL-2.0.txt'),
}
const NAMED = /^(un)?licen[cs]e|^copying|^copyright|^notice/i

/** The license files of a package. Of a choice that includes MIT, that one is taken, so Apache's long text can go. */
function texts(dir, license, name) {
  let files = readdirSync(dir, { withFileTypes: true })
    .filter(f => f.isFile() && NAMED.test(f.name))
    .map(f => f.name)
    .sort()
  if (/\bMIT\b/.test(license) && !/ AND /.test(license) && files.some(f => /mit/i.test(f)))
    files = files.filter(f => !/apache|zlib|bsl|boost|unlicense|0bsd/i.test(f))
  if (files.length) return files.map(f => read(path.join(dir, f)))
  const id = Object.keys(MISSING).find(x => license.split(/ OR |\/| \/ /).includes(x))
  if (!id) throw Error(`${name} has no license file, and ${license} is not in scripts/licenses`)
  return [MISSING[id]]
}

/** @type {Map<string, { name: string, version: string, license: string, link: string, by: string, texts: string[] }>} */
const all = new Map()
for (const target of ['x86_64-pc-windows-msvc', 'x86_64-unknown-linux-gnu']) {
  const d = JSON.parse(
      execFileSync('cargo', ['metadata', '--format-version', '1', '--locked', '--filter-platform', target], {
        cwd: root,
        maxBuffer: 1 << 28,
        stdio: ['ignore', 'pipe', 'inherit'],
      }),
    ),
    packages = new Map(d.packages.map(p => [p.id, p])),
    nodes = new Map(d.resolve.nodes.map(n => [n.id, n])),
    seen = new Set(d.workspace_members),
    next = [...seen]
  while (next.length)
    for (const x of nodes.get(next.pop()).deps)
      // Tools for building and testing are not in the app.
      if (!seen.has(x.pkg) && x.dep_kinds.some(k => !k.kind)) {
        seen.add(x.pkg)
        next.push(x.pkg)
      }
  for (const id of seen) {
    const p = packages.get(id)
    if (!p.source) continue
    all.set(p.name + ' ' + p.version, {
      name: p.name,
      version: p.version,
      license: p.license ?? 'see below',
      link: p.repository ?? `https://crates.io/crates/${p.name}`,
      by: p.authors.map(a => a.replace(/ *<.*>/, '')).join(', '),
      texts: texts(path.dirname(p.manifest_path), p.license ?? '', p.name),
    })
  }
}
// What the interface is made of. React brings its scheduler.
const desktop = createRequire(root + 'apps/desktop/package.json'),
  home = (from, name) => {
    for (const d of from.resolve.paths(name) ?? [])
      if (existsSync(path.join(d, name))) return realpathSync(path.join(d, name))
    throw Error(`${name} is not installed. Run pnpm install.`)
  }
const add = (from, name) => {
  const dir = home(from, name),
    p = JSON.parse(read(path.join(dir, 'package.json'))),
    link = (p.repository?.url ?? p.homepage ?? '').replace(/^git\+/, '').replace(/\.git$/, ''),
    nucleo = name.startsWith('nucleo-')
  all.set(name + ' ' + p.version, {
    name,
    version: p.version,
    license: nucleo ? 'Nucleo Icons License' : p.license,
    link: nucleo ? 'https://nucleoapp.com' : link,
    by: '',
    texts: nucleo ? [extra('nucleo.txt')] : texts(dir, p.license, name),
  })
  for (const x of Object.keys(p.dependencies ?? {})) add(createRequire(path.join(dir, 'package.json')), x)
}
for (const x of Object.keys(JSON.parse(read(root + 'apps/desktop/package.json')).dependencies)) add(desktop, x)
// Linked in without being a package of its own.
all.set('Rust', {
  name: 'Rust standard library',
  version: '',
  license: 'MIT OR Apache-2.0',
  link: 'https://github.com/rust-lang/rust',
  by: 'The Rust Project Developers',
  texts: [MISSING.MIT],
})
all.set('WebView2', {
  name: 'Microsoft Edge WebView2 loader',
  version: '',
  license: 'BSD-3-Clause',
  link: 'https://www.nuget.org/packages/Microsoft.Web.WebView2',
  by: '',
  texts: [extra('webview2.txt')],
})

// Many share a text, which then stands there once.
const groups = new Map()
for (const p of [...all.values()].sort((a, b) => (a.name.toLowerCase() < b.name.toLowerCase() ? -1 : 1))) {
  const text = p.texts.map(t => t.trim().replace(/[ \t]+$/gm, '')).join('\n\n')
  // The text for packages without one names nobody, so their authors stand beside them.
  const by = Object.values(MISSING).some(m => p.texts.includes(m)) && p.by ? `, by ${p.by}` : ''
  const line = `${p.name}${p.version && ' ' + p.version} (${p.license})${by}\n  ${p.link}`,
    key = text.replace(/\s+/g, ' ')
  if (groups.has(key)) groups.get(key).lines.push(line)
  else groups.set(key, { text, lines: [line] })
}
const rule = '='.repeat(80),
  out =
    `Iris contains the work of others. These are the libraries in it and their licenses.
The source code of each one is at its address.

${rule}
` + [...groups.values()].map(g => `${g.lines.join('\n')}\n\n${g.text}\n\n${rule}\n`).join('')

if (process.argv.includes('--check')) {
  if (!existsSync(OUT) || read(OUT) !== out) {
    console.error('The license texts are out of date. Run pnpm licenses.')
    process.exit(1)
  }
} else writeFileSync(OUT, out)
console.log(`${all.size} libraries, ${groups.size} texts, ${Math.round(out.length / 1024)} KB`)
