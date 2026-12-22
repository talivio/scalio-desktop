import { useId, useState, type ReactNode } from 'react'
import { Button, Select, useT } from '@talivio/shell'
import { Segments } from '../../app/parts'
import type { Format, JobSpec, Model, Preset, Size } from '../../bridge'
import { DEFAULT_WIDTH, MAX_WIDTH, MIN_WIDTH, PRESETS } from './spec'
import type { Upscaler } from './useUpscaler'

function Row({ label, children }: { label: string; children: (id: string) => ReactNode }) {
  const id = useId()
  return (
    <div className="sc-field">
      <span id={id} className="sc-field-label">
        {label}
      </span>
      {children(id)}
    </div>
  )
}

export function SpecPanel({ upscaler }: { upscaler: Upscaler }) {
  const t = useT()
  const { spec, setSpec, images } = upscaler
  const set = (more: Partial<JobSpec>) => setSpec({ ...spec, ...more })
  // Switching between the kinds of size keeps what was chosen in each.
  const [last, setLast] = useState<{ [K in Size['kind']]: Extract<Size, { kind: K }> }>({
    scale: { kind: 'scale', factor: 2 },
    width: { kind: 'width', pixels: DEFAULT_WIDTH },
    preset: { kind: 'preset', preset: 'hero' },
  })
  const { size } = spec
  const setSize = (next: Size) => {
    setLast((old) => ({ ...old, [next.kind]: next }))
    set({ size: next })
  }
  const presetName = (name: string, preset: Preset) => ({ value: preset, label: `${name} · ${PRESETS[preset].join(' × ')}` })
  const badWidth = size.kind === 'width' && !(size.pixels >= MIN_WIDTH && size.pixels <= MAX_WIDTH)

  return (
    <aside className="sc-panel" aria-label={t('Settings for the next images')}>
      <Row label={t('Kind of image')}>
        {(id) => (
          <Segments<Model>
            labelledBy={id}
            value={spec.model}
            onChange={(model) => set({ model })}
            options={[
              { value: 'photo', label: t('Photo') },
              { value: 'drawing', label: t('Drawing or logo') },
            ]}
          />
        )}
      </Row>
      <Row label={t('Size')}>
        {(id) => (
          <>
            <Segments<Size['kind']>
              labelledBy={id}
              value={size.kind}
              onChange={(kind) => set({ size: last[kind] })}
              options={[
                { value: 'scale', label: t('Scale') },
                { value: 'width', label: t('Width') },
                { value: 'preset', label: t('Web sizes') },
              ]}
            />
            {size.kind === 'scale' && (
              <Segments
                label={t('Scale')}
                value={String(size.factor)}
                onChange={(factor) => setSize({ kind: 'scale', factor: Number(factor) })}
                options={['2', '3', '4'].map((value) => ({ value, label: `${value}×` }))}
              />
            )}
            {size.kind === 'width' && (
              <label className="sc-width">
                <input
                  className="tv-input cut-sm"
                  type="number"
                  min={MIN_WIDTH}
                  max={MAX_WIDTH}
                  value={Number.isNaN(size.pixels) ? '' : size.pixels}
                  aria-label={t('Width in pixels')}
                  aria-invalid={badWidth || Number.isNaN(size.pixels)}
                  onChange={(e) => setSize({ kind: 'width', pixels: e.target.valueAsNumber })}
                />
                <span>{t('pixels wide')}</span>
              </label>
            )}
            {size.kind === 'preset' && (
              <>
                <Select
                  aria-label={t('Web sizes')}
                  value={size.preset}
                  onChange={(preset) => setSize({ kind: 'preset', preset: preset as Preset })}
                  options={[
                    presetName(t('Hero image'), 'hero'),
                    presetName(t('Card'), 'card'),
                    presetName('Instagram', 'instagram'),
                    presetName('Open Graph', 'openGraph'),
                  ]}
                />
                <p className="sc-hint">{t('The image is cut around its centre to fit this shape.')}</p>
              </>
            )}
          </>
        )}
      </Row>
      <Row label={t('Save as')}>
        {(id) => (
          <Segments<Format>
            labelledBy={id}
            value={spec.format}
            onChange={(format) => set({ format })}
            options={[
              { value: 'png', label: 'PNG' },
              { value: 'jpeg', label: 'JPEG' },
              { value: 'webp', label: 'WebP' },
            ]}
          />
        )}
      </Row>
      {spec.format !== 'png' && (
        <Row label={t('Quality')}>
          {(id) => (
            <span className="sc-quality">
              <input
                type="range"
                min={1}
                max={100}
                value={spec.quality}
                aria-labelledby={id}
                onChange={(e) => set({ quality: e.target.valueAsNumber })}
              />
              <output>{spec.quality}</output>
            </span>
          )}
        </Row>
      )}
      <div className="sc-start">
        <Button variant="primary" disabled={!upscaler.canStart} onClick={upscaler.start}>
          {images.length > 1 ? t('Enlarge {n, plural, one {# image} other {# images}}', { n: images.length }) : t('Enlarge image')}
        </Button>
        <p className="sc-hint">{t('Results are saved next to the originals. The originals are never changed.')}</p>
      </div>
    </aside>
  )
}
