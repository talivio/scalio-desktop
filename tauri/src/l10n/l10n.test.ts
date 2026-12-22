/// <reference types="node" />
import { execFileSync } from 'node:child_process'
import { expect, it } from 'vitest'
import { LANG_KEY, LANGUAGES } from '@talivio/shell'
import { loadAppCatalog, OLD_LANG_KEY, takeOverLanguage } from './catalog'
import { createFormat, formatSize } from './format'

it('takes over the language of the old app once', () => {
  localStorage.setItem(OLD_LANG_KEY, 'tr')
  takeOverLanguage()
  expect(localStorage.getItem(LANG_KEY)).toBe('tr')
  localStorage.setItem(OLD_LANG_KEY, 'de')
  takeOverLanguage()
  expect(localStorage.getItem(LANG_KEY)).toBe('tr')
})

it('ignores a language it does not have', () => {
  localStorage.setItem(OLD_LANG_KEY, 'xx')
  takeOverLanguage()
  expect(localStorage.getItem(LANG_KEY)).toBeNull()
})

it('has every text in all 9 languages', () => {
  expect(LANGUAGES).toHaveLength(9)
  expect(execFileSync(process.execPath, ['scripts/i18n-check.mjs'], { encoding: 'utf8' })).toContain('i18n-check: ok')
}, 30_000)

it('loads a catalog of its own for every language', async () => {
  const loaded = await Promise.all(LANGUAGES.map((l) => loadAppCatalog(l.code)))
  const texts = loaded.map((c) => JSON.stringify(c['Drop images or a folder here']))
  expect(texts.every(Boolean)).toBe(true)
  expect(new Set(texts).size).toBe(9)
})

it('formats sizes like Windows, in the language', () => {
  expect(formatSize(0, 'en')).toBe('0 byte')
  expect(formatSize(1536 * 1024 * 1024, 'en')).toBe('1.5 GB')
  expect(formatSize(1536 * 1024 * 1024, 'de')).toBe('1,5\u00a0GB')
  expect(createFormat('pseudo').number(1234)).toBe('1,234')
})
