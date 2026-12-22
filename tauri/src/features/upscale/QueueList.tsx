import { Button, IconAlert, IconButton, IconCheck, IconClose, IconFolder, Spinner, useT, type TFunction } from '@talivio/shell'
import { IconCompare } from '../../app/icons'
import type { Job } from '../../bridge'
import { errorText } from '../../l10n/messages'
import { useFormat } from '../../l10n/format'
import { Thumbnail } from './Thumbnail'
import { isOver, type Upscaler } from './useUpscaler'

function statusText(t: TFunction, job: Job): string {
  switch (job.status) {
    case 'queued':
      return t('Waiting')
    case 'processing':
      return t('Enlarging…')
    case 'completed':
      return t('Done')
    case 'cancelled':
      return t('Cancelled')
    case 'failed':
      return errorText(t, job.error ?? 'unknown')
  }
}

function JobRow({ job, onCancel, onCompare, onReveal }: { job: Job; onCancel: () => void; onCompare: () => void; onReveal: () => void }) {
  const t = useT()
  const format = useFormat()
  const working = job.status === 'processing'
  return (
    <li className="sc-job" data-status={job.status}>
      <Thumbnail path={job.source} />
      <div className="sc-job-text">
        <span className="sc-name" title={job.source}>
          <bdi>{job.name}</bdi>
        </span>
        <span className="sc-job-status">
          {job.status === 'completed' && <IconCheck size={15} />}
          {job.status === 'failed' && <IconAlert size={15} />}
          {working && <Spinner size={13} />}
          <span>{statusText(t, job)}</span>
          {working && <span className="sc-num">{format.percent(job.progress / 100)}</span>}
          {job.status !== 'failed' && job.width > 0 && (
            <bdi dir="ltr" className="sc-num">
              {job.width} × {job.height}
            </bdi>
          )}
        </span>
        {working && (
          <span
            className="tv-progress"
            role="progressbar"
            aria-label={job.name}
            aria-valuemin={0}
            aria-valuemax={100}
            aria-valuenow={Math.round(job.progress)}
          >
            <i style={{ inlineSize: `${job.progress}%` }} />
          </span>
        )}
      </div>
      <div className="sc-job-actions">
        {job.status === 'completed' && (
          <>
            <Button compact onClick={onCompare}>
              <IconCompare size={16} />
              {t('Compare')}
            </Button>
            <IconButton compact label={t('Show in folder')} onClick={onReveal}>
              <IconFolder size={16} />
            </IconButton>
          </>
        )}
        {!isOver(job) && (
          <IconButton compact label={t('Cancel {name}', { name: job.name })} onClick={onCancel}>
            <IconClose size={16} />
          </IconButton>
        )}
      </div>
    </li>
  )
}

export function QueueList({ upscaler, onCompare, onReveal }: { upscaler: Upscaler; onCompare: (job: Job) => void; onReveal: (job: Job) => void }) {
  const t = useT()
  const { jobs } = upscaler
  if (jobs.length === 0) return null
  const open = jobs.filter((job) => !isOver(job)).length
  return (
    <section className="sc-section">
      <header className="sc-section-head">
        <h2 className="sc-section-title">{t('Queue')}</h2>
        <div className="sc-actions">
          {open > 1 && (
            <Button compact onClick={() => upscaler.cancel()}>
              {t('Cancel all')}
            </Button>
          )}
          {open < jobs.length && (
            <Button compact onClick={upscaler.clearFinished}>
              {t('Clear finished')}
            </Button>
          )}
        </div>
      </header>
      <ul className="sc-jobs">
        {jobs.map((job) => (
          <JobRow
            key={job.id}
            job={job}
            onCancel={() => upscaler.cancel(job.id)}
            onCompare={() => onCompare(job)}
            onReveal={() => onReveal(job)}
          />
        ))}
      </ul>
    </section>
  )
}
