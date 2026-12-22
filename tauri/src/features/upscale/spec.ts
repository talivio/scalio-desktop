import type { ImageInfo, JobSpec, Preset } from '../../bridge'

export const DEFAULT_SPEC: JobSpec = { model: 'photo', size: { kind: 'scale', factor: 2 }, format: 'png', quality: 90 }
export const DEFAULT_WIDTH = 2000
export const MIN_WIDTH = 16
export const MAX_WIDTH = 65_535

export const PRESETS: Record<Preset, [width: number, height: number]> = {
  hero: [2560, 1440],
  card: [1200, 800],
  instagram: [1080, 1350],
  openGraph: [1200, 630],
}

export function validSpec({ size, quality }: JobSpec): boolean {
  const whole = (n: number, min: number, max: number) => Number.isInteger(n) && n >= min && n <= max
  return whole(quality, 1, 100) && (size.kind !== 'width' || whole(size.pixels, MIN_WIDTH, MAX_WIDTH))
}

/** Size of the result, the same sum as in the engine crate; null when the size of the image is not known. */
export function outputSize({ size }: JobSpec, image: Pick<ImageInfo, 'width' | 'height'>): [number, number] | null {
  if (size.kind === 'preset') return PRESETS[size.preset]
  const { width, height } = image
  if (!width || !height) return null
  if (size.kind === 'scale') return [width * size.factor, height * size.factor]
  return [size.pixels, Math.max(1, Math.round((height * size.pixels) / width))]
}
