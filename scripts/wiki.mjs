// Copies docs/wiki to the wiki on GitHub, which is a repository of its own. `--dry` only writes the pages to a folder.
// The wiki has to be turned on and needs its first page, made on GitHub, before this works.
import { execFileSync } from 'node:child_process'
import { mkdtempSync, readdirSync, readFileSync, rmSync, writeFileSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join, posix } from 'node:path'
import { fileURLToPath } from 'node:url'

const REPO = 'https://github.com/xbxstudios/project-iris'
const from = fileURLToPath(new URL('../docs/wiki/', import.meta.url))
const to = mkdtempSync(join(tmpdir(), 'iris-wiki-'))
const git = (...args) => execFileSync('git', ['-C', to, ...args], { encoding: 'utf8' })

/** The wiki knows its pages without `.md`, and nothing outside itself. */
const link = target => {
  if (/^(https?:|#)/.test(target)) return target
  const [path, anchor] = target.split('#')
  const end = anchor ? '#' + anchor : ''
  // Pictures come straight from the repository, so the wiki needs no copies.
  if (path.endsWith('.webp')) return `${REPO}/raw/main/${posix.join('docs/wiki', path)}`
  return path.includes('/')
    ? `${REPO}/blob/main/${posix.join('docs/wiki', path)}${end}`
    : path.replace(/\.md$/, '') + end
}

const dry = process.argv.includes('--dry')
if (!dry) {
  try {
    git('clone', '--quiet', '--depth', '1', REPO + '.wiki.git', '.')
  } catch {
    console.error(`The wiki can't be opened. Turn it on in ${REPO}/settings and make its first page: ${REPO}/wiki/_new`)
    process.exit(1)
  }
  // A page deleted here goes there too.
  for (const f of readdirSync(to)) if (f.endsWith('.md')) rmSync(join(to, f))
}
for (const f of readdirSync(from)) {
  const text = readFileSync(join(from, f), 'utf8')
  writeFileSync(
    join(to, f),
    text.replace(/\]\(([^)\s]+)\)/g, (_, t) => `](${link(t)})`),
  )
}
if (dry) console.log(to)
else {
  git('add', '--all')
  if (git('status', '--porcelain')) {
    git('commit', '--quiet', '--message', 'docs: update from the repository')
    git('push', '--quiet')
    console.log(`Updated ${REPO}/wiki`)
  } else console.log('The wiki is up to date.')
  rmSync(to, { recursive: true, force: true })
}
