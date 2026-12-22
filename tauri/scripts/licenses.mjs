#!/usr/bin/env node
// Writes the licence texts of everything built into the app: Rust crates, npm packages, fonts and icons.
//   node scripts/licenses.mjs --out THIRD-PARTY-LICENSES.txt     node scripts/licenses.mjs --summary
// Fails on a licence that is not on the list below, so a new dependency is looked at before it ships.
import { execFileSync } from 'node:child_process'
import { existsSync, readdirSync, readFileSync, writeFileSync } from 'node:fs'
import { dirname, join } from 'node:path'
import { fileURLToPath } from 'node:url'

const root = join(dirname(fileURLToPath(import.meta.url)), '..')
const allowed = new Set([
  '0BSD', 'Apache-2.0', 'Apache-2.0 WITH LLVM-exception', 'BSD-1-Clause', 'BSD-2-Clause', 'BSD-3-Clause', 'BSL-1.0',
  'CC0-1.0', 'CDLA-Permissive-2.0', 'ISC', 'MIT', 'MIT-0', 'MPL-2.0', 'OFL-1.1', 'Unicode-3.0', 'Unlicense', 'Zlib',
])

function isAllowed(expression) {
  // One allowed choice of an OR is enough, every part of an AND is needed.
  const text = expression.replaceAll('/', ' OR ').replace(/[()]/g, ' ')
  if (expression.includes('(') && / AND /.test(expression)) {
    return text.split(/ OR | AND /).every((part) => allowed.has(part.trim()))
  }
  return text.split(' OR ').some((choice) => choice.split(' AND ').every((part) => allowed.has(part.trim())))
}

function licenceFiles(folder) {
  return readdirSync(folder)
    .filter((name) => /^(licen[cs]e|copying|notice|unlicense)/i.test(name) && !/\.(rs|js|json|toml)$/i.test(name))
    .sort()
    .flatMap((name) => {
      try {
        return [readFileSync(join(folder, name), 'utf8').replaceAll('\r\n', '\n').trim()]
      } catch {
        return [] // a folder of that name
      }
    })
}

function crates() {
  const found = new Map()
  for (const target of ['x86_64-pc-windows-msvc', 'aarch64-apple-darwin', 'x86_64-unknown-linux-gnu']) {
    const json = execFileSync(
      'cargo',
      ['metadata', '--format-version', '1', '--locked', '--filter-platform', target, '--manifest-path', join(root, 'src-tauri', 'Cargo.toml')],
      { encoding: 'utf8', maxBuffer: 1 << 28 },
    )
    const meta = JSON.parse(json)
    const nodes = new Map(meta.resolve.nodes.map((node) => [node.id, node]))
    const own = new Set(meta.workspace_members)
    const seen = new Set()
    const open = [...own]
    while (open.length) {
      const id = open.pop()
      if (seen.has(id)) continue
      seen.add(id)
      for (const dep of nodes.get(id).deps) {
        if (dep.dep_kinds.some((kind) => kind.kind === null)) open.push(dep.pkg)
      }
    }
    for (const pack of meta.packages) {
      if (!seen.has(pack.id) || own.has(pack.id)) continue
      const folder = dirname(pack.manifest_path)
      found.set(`${pack.name} ${pack.version}`, {
        name: `${pack.name} ${pack.version}`,
        licence: pack.license ?? 'see text',
        url: pack.repository ?? '',
        texts: licenceFiles(folder),
      })
    }
  }
  return [...found.values()]
}

function packages() {
  const list = join(root, 'build', 'bundled-packages.json')
  if (!existsSync(list)) throw new Error('run "npm run build" first: it writes build/bundled-packages.json')
  return JSON.parse(readFileSync(list, 'utf8')).map((name) => {
    const folder = join(root, 'node_modules', name)
    const pack = JSON.parse(readFileSync(join(folder, 'package.json'), 'utf8'))
    return { name: `${name} ${pack.version}`, licence: pack.license ?? 'see text', url: '', texts: licenceFiles(folder) }
  })
}

const isc = `ISC License

Copyright (c) for portions of Lucide are held by Cole Bemis 2013-2022 as part of Feather (MIT). All other copyright (c)
for portions of Lucide are held by Lucide Contributors 2022.

Permission to use, copy, modify, and/or distribute this software for any purpose with or without fee is hereby granted,
provided that the above copyright notice and this permission notice appear in all copies.

THE SOFTWARE IS PROVIDED "AS IS" AND THE AUTHOR DISCLAIMS ALL WARRANTIES WITH REGARD TO THIS SOFTWARE INCLUDING ALL
IMPLIED WARRANTIES OF MERCHANTABILITY AND FITNESS. IN NO EVENT SHALL THE AUTHOR BE LIABLE FOR ANY SPECIAL, DIRECT,
INDIRECT, OR CONSEQUENTIAL DAMAGES OR ANY DAMAGES WHATSOEVER RESULTING FROM LOSS OF USE, DATA OR PROFITS, WHETHER IN AN
ACTION OF CONTRACT, NEGLIGENCE OR OTHER TORTIOUS ACTION, ARISING OUT OF OR IN CONNECTION WITH THE USE OR PERFORMANCE OF
THIS SOFTWARE.`

const fonts = join(root, 'vendor', 'talivio-desktop', 'design', 'fonts', 'OFL.txt')
const all = [
  ...crates(),
  ...packages(),
  { name: 'Outfit, Inter, JetBrains Mono (fonts)', licence: 'OFL-1.1', url: '', texts: [readFileSync(fonts, 'utf8').replaceAll('\r\n', '\n').trim()] },
  { name: 'Lucide (icons)', licence: 'ISC', url: 'https://lucide.dev', texts: [isc] },
].sort((a, b) => a.name.localeCompare(b.name, 'en'))

const refused = all.filter((item) => !isAllowed(item.licence))
if (refused.length) {
  console.error(`Licences to look at:\n${refused.map((item) => `  ${item.name}: ${item.licence}`).join('\n')}`)
  process.exit(1)
}

const out = process.argv.indexOf('--out')
if (out > 0) {
  // The same text is written once, under the names of everything it covers.
  const texts = new Map()
  for (const item of all) for (const text of item.texts) texts.set(text, [...(texts.get(text) ?? []), item.name])
  const list = all.map((item) => `${item.name}: ${item.licence}${item.url ? ` (${item.url})` : ''}`).join('\n')
  const line = '-'.repeat(78)
  const body = [...texts].map(([text, names]) => `${line}\n${[...new Set(names)].join(', ')}\n${line}\n\n${text}\n`).join('\n')
  writeFileSync(process.argv[out + 1], `Scalio is built with the software below.\nThe upscaling engine has its own licence files in the engine folder.\n\n${list}\n\n${body}`)
}

const counts = new Map()
for (const item of all) counts.set(item.licence, (counts.get(item.licence) ?? 0) + 1)
console.log([...counts].sort((a, b) => b[1] - a[1]).map(([licence, count]) => `${String(count).padStart(4)}  ${licence}`).join('\n'))
const silent = all.filter((item) => !item.texts.length).map((item) => item.name)
console.log(`${all.length} items, ${silent.length} without a licence file of their own${silent.length ? `: ${silent.join(', ')}` : ''}`)
