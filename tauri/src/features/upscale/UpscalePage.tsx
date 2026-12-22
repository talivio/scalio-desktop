import { useState } from 'react'
import { Button, IconButton, IconClose, Spinner, useT } from '@talivio/shell'
import { IconImages } from '../../app/icons'
import { ErrorNotice } from '../../app/parts'
import type { ImageInfo, Job } from '../../bridge'
import { useFormat } from '../../l10n/format'
import { CompareDialog } from './CompareDialog'
import { QueueList } from './QueueList'
import { outputSize } from './spec'
import { SpecPanel } from './SpecPanel'
import { Thumbnail } from './Thumbnail'
import type { Upscaler } from './useUpscaler'

function ImageTile({ image, upscaler }: { image: ImageInfo; upscaler: Upscaler }) {
  const t = useT()
  const format = useFormat()
  const result = outputSize(upscaler.spec, image)
  return (
    <li className="sc-tile">
      <Thumbnail path={image.path} />
      <span className="sc-name" title={image.path}>
        <bdi>{image.name}</bdi>
      </span>
      <span className="sc-tile-size sc-num">
        {image.width > 0 && <span>{`${image.width} × ${image.height}`}</span>}
        <span>{format.size(image.bytes)}</span>
      </span>
      {result && result.every(Number.isFinite) && (
        <span className="sc-tile-result sc-num">{t('becomes {size}', { size: `${result[0]} × ${result[1]}` })}</span>
      )}
      <IconButton compact className="sc-tile-remove" label={t('Remove {name}', { name: image.name })} onClick={() => upscaler.removeImage(image.path)}>
        <IconClose size={14} />
      </IconButton>
    </li>
  )
}

export function UpscalePage({ upscaler, onReveal, onPickImages }: { upscaler: Upscaler; onReveal: (job: Job) => void; onPickImages: () => void }) {
  const t = useT()
  const [compared, setCompared] = useState<Job | null>(null)
  const { images, jobs, dragging, reading } = upscaler
  const empty = images.length === 0 && jobs.length === 0
  const pickers = (
    <div className="sc-actions">
      <Button variant={empty ? 'primary' : 'secondary'} onClick={onPickImages}>
        {t('Choose images…')}
      </Button>
      <Button onClick={upscaler.pickFolder}>{t('Choose a folder…')}</Button>
      {reading && <Spinner size={18} />}
    </div>
  )

  return (
    <div className="sc-work" data-dragging={dragging || undefined}>
      <main className="sc-main">
        {upscaler.engineError && <ErrorNotice error={upscaler.engineError} onRetry={upscaler.checkEngine} />}
        <section className="sc-drop cut" data-empty={empty || undefined}>
          <IconImages size={empty ? 44 : 24} />
          <div className="sc-drop-text">
            {empty ? <h1 className="sc-title">{t('Drop images or a folder here')}</h1> : <h2 className="sc-section-title">{t('Drop images or a folder here')}</h2>}
            <p className="sc-hint">{t('JPEG, PNG, WebP, TIFF and BMP. Everything stays on this computer.')}</p>
          </div>
          {pickers}
        </section>
        {images.length > 0 && (
          <section className="sc-section">
            <header className="sc-section-head">
              <h2 className="sc-section-title">{t('{n, plural, one {# image chosen} other {# images chosen}}', { n: images.length })}</h2>
              <Button compact onClick={upscaler.clearImages}>
                {t('Remove all')}
              </Button>
            </header>
            <ul className="sc-tiles">
              {images.map((image) => (
                <ImageTile key={image.path} image={image} upscaler={upscaler} />
              ))}
            </ul>
          </section>
        )}
        <QueueList upscaler={upscaler} onCompare={setCompared} onReveal={onReveal} />
      </main>
      <SpecPanel upscaler={upscaler} />
      {compared && <CompareDialog job={compared} onClose={() => setCompared(null)} onReveal={() => onReveal(compared)} />}
    </div>
  )
}
