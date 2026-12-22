#!/usr/bin/env node
// Catalog coverage check: en holds exactly the t('…') texts of src, and every language has every msgid of en with a
// non-empty text, the same {placeholders} and, for a plural, the plural forms its language needs. Exit 1 on a failure.
//
//   node scripts/i18n-check.mjs            check
//   node scripts/i18n-check.mjs --list     print the texts used in src as JSON
import { existsSync, readdirSync, readFileSync } from 'node:fs'
import { dirname, join } from 'node:path'
import { fileURLToPath } from 'node:url'

const src = join(dirname(fileURLToPath(import.meta.url)), '..', 'src')
const LANGS = ['en', 'tr', 'et', 'de', 'ar', 'es', 'fi', 'fr', 'pl']

const unescape = (s) => s.replace(/\\(.)/g, (_, c) => ({ n: '\n', t: '\t' })[c] ?? c)

/** Every literal first argument of t(…) in the sources. */
function usedTexts() {
  const texts = new Set()
  for (const file of readdirSync(src, { recursive: true })) {
    if (!/\.tsx?$/.test(file) || /\.test\.|^test/.test(file)) continue
    const code = readFileSync(join(src, file), 'utf8')
    for (const m of code.matchAll(/\bt\(\s*(?:'((?:[^'\\\n]|\\.)*)'|"((?:[^"\\\n]|\\.)*)")/g)) texts.add(unescape(m[1] ?? m[2]))
  }
  return texts
}

/** Minimal .po reader: msgid -> msgstr, header skipped. */
function readPo(file) {
  const out = new Map()
  let id = null
  let field = null
  let text = { id: '', str: '' }
  const flush = () => {
    if (id !== null && text.id !== '') out.set(text.id, text.str)
    id = null
    text = { id: '', str: '' }
  }
  for (const raw of readFileSync(file, 'utf8').split(/\r?\n/)) {
    const line = raw.trim()
    const start = /^(msgid|msgstr)\s+"(.*)"$/.exec(line)
    if (start) {
      if (start[1] === 'msgid') flush()
      id = ''
      field = start[1] === 'msgid' ? 'id' : 'str'
      text[field] = unescape(start[2])
    } else if (/^".*"$/.test(line) && field) text[field] += unescape(line.slice(1, -1))
  }
  flush()
  return out
}

/** Placeholder names and plural forms of an ICU text. */
function shape(message) {
  const names = new Set()
  const plurals = []
  const walk = (s) => {
    for (let i = 0; i < s.length; i++) {
      if (s[i] !== '{') continue
      let depth = 1
      let j = i + 1
      while (j < s.length && depth > 0) {
        if (s[j] === '{') depth++
        else if (s[j] === '}') depth--
        j++
      }
      if (depth > 0) throw new Error('unbalanced braces')
      const body = s.slice(i + 1, j - 1)
      const plural = /^(\w+),\s*plural,\s*/.exec(body)
      if (plural) {
        names.add(plural[1])
        const forms = new Map()
        let rest = body.slice(plural[0].length)
        let m
        while ((m = /^\s*(=\d+|\w+)\s*\{/.exec(rest))) {
          let d = 1
          let k = m[0].length
          while (k < rest.length && d > 0) {
            if (rest[k] === '{') d++
            else if (rest[k] === '}') d--
            k++
          }
          const form = rest.slice(m[0].length, k - 1)
          forms.set(m[1], form)
          walk(form)
          rest = rest.slice(k)
        }
        if (rest.trim() !== '') throw new Error('broken plural')
        plurals.push(forms)
      } else if (/^\w+$/.test(body)) names.add(body)
      else throw new Error(`unknown placeholder {${body}}`)
      i = j - 1
    }
  }
  walk(message)
  return { names: [...names].sort().join(','), plurals }
}

const used = usedTexts()
if (process.argv.includes('--list')) {
  console.log(JSON.stringify([...used], null, 1))
  process.exit(0)
}

let failed = false
const catalogs = new Map()
for (const lang of LANGS) {
  const file = join(src, 'locales', lang, 'messages.po')
  if (existsSync(file)) catalogs.set(lang, readPo(file))
  else {
    console.error(`${lang}: ${file} is missing`)
    failed = true
  }
}

for (const [lang, catalog] of catalogs) {
  const errors = []
  const needed = new Intl.PluralRules(lang).resolvedOptions().pluralCategories
  let same = 0
  for (const id of used) {
    const text = catalog.get(id)
    const label = JSON.stringify(id).slice(0, 80)
    if (text === undefined) errors.push(`missing ${label}`)
    else if (text.trim() === '') errors.push(`empty ${label}`)
    else {
      try {
        const [a, b] = [shape(id), shape(text)]
        if (a.names !== b.names) errors.push(`placeholders {${b.names}} instead of {${a.names}} in ${label}`)
        if (a.plurals.length > 0 && b.plurals.length === 0) errors.push(`no plural in ${label}`)
        for (const forms of b.plurals) {
          // `many` for a million in es and fr never comes up on its own and falls back to `other`.
          const missing = needed.filter((c) => !forms.has(c) && !(c === 'many' && ['es', 'fr'].includes(lang)))
          if (missing.length > 0) errors.push(`plural form ${missing.join(', ')} missing in ${label}`)
        }
      } catch (e) {
        errors.push(`${e.message} in ${label}`)
      }
      if (text === id) same++
    }
  }
  for (const id of catalog.keys()) if (!used.has(id)) errors.push(`not used in src: ${JSON.stringify(id).slice(0, 80)}`)
  console.log(`${lang}  ${catalog.size} texts${lang === 'en' ? '' : `, ${same} same as English`}`)
  if (errors.length > 0) failed = true
  for (const e of errors) console.error(`  ${lang}: ${e}`)
}
if (failed) {
  console.error('i18n-check: FAILED')
  process.exit(1)
}
console.log(`i18n-check: ok (${used.size} texts, ${catalogs.size} languages)`)
