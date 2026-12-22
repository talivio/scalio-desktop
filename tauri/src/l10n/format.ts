import { useMemo } from 'react'
import { useLanguage } from '@talivio/shell'

const UNITS = ['byte', 'kilobyte', 'megabyte', 'gigabyte', 'terabyte'] as const

/** Sizes in steps of 1024 like Windows Explorer, so a file shows the same number in both. */
export function formatSize(bytes: number, lang: string): string {
  let value = Math.max(0, bytes)
  let unit = 0
  while (value >= 1024 && unit < UNITS.length - 1) {
    value /= 1024
    unit++
  }
  return new Intl.NumberFormat(lang, {
    style: 'unit',
    unit: UNITS[unit],
    unitDisplay: 'short',
    maximumFractionDigits: unit < 2 || value >= 100 ? 0 : 1,
  }).format(value)
}

export interface Format {
  size: (bytes: number) => string
  number: (n: number) => string
  percent: (ratio: number) => string
}

export function createFormat(lang: string): Format {
  const locale = lang === 'pseudo' ? 'en' : lang
  const number = new Intl.NumberFormat(locale)
  const percent = new Intl.NumberFormat(locale, { style: 'percent', maximumFractionDigits: 0 })
  return {
    size: (b) => formatSize(b, locale),
    number: (n) => number.format(n),
    percent: (r) => percent.format(r),
  }
}

export function useFormat(): Format {
  const { lang } = useLanguage()
  return useMemo(() => createFormat(lang), [lang])
}
