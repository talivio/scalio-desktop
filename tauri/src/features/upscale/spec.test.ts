import { expect, it } from 'vitest'
import { DEFAULT_SPEC, outputSize, validSpec } from './spec'

it('works out the size of the result like the engine crate', () => {
  const image = { width: 1000, height: 333 }
  expect(outputSize({ ...DEFAULT_SPEC, size: { kind: 'scale', factor: 3 } }, image)).toEqual([3000, 999])
  expect(outputSize({ ...DEFAULT_SPEC, size: { kind: 'width', pixels: 1500 } }, image)).toEqual([1500, 500])
  expect(outputSize({ ...DEFAULT_SPEC, size: { kind: 'width', pixels: 16 } }, { width: 5000, height: 10 })).toEqual([16, 1])
  expect(outputSize({ ...DEFAULT_SPEC, size: { kind: 'preset', preset: 'openGraph' } }, { width: 0, height: 0 })).toEqual([1200, 630])
  expect(outputSize(DEFAULT_SPEC, { width: 0, height: 0 })).toBeNull()
})

it('refuses a width or a quality the engine crate would refuse', () => {
  const width = (pixels: number) => validSpec({ ...DEFAULT_SPEC, size: { kind: 'width', pixels } })
  expect([15, 16, 65_535, 65_536, 20.5, NaN].map(width)).toEqual([false, true, true, false, false, false])
  expect(validSpec({ ...DEFAULT_SPEC, quality: 0 })).toBe(false)
})
