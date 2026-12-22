import { useEffect, useState } from 'react'
import { Button, Dialog, DialogActions, Spinner, useT } from '@talivio/shell'
import { ErrorNotice, Segments } from '../../app/parts'
import { toBridgeError, useBridge, type BridgeError, type Comparison, type Job, type View } from '../../bridge'

export function CompareDialog({ job, onClose, onReveal }: { job: Job; onClose: () => void; onReveal: () => void }) {
  const t = useT()
  const bridge = useBridge()
  const [view, setView] = useState<View>('fit')
  const [at, setAt] = useState(50)
  const [shown, setShown] = useState<Comparison | null>(null)
  const [error, setError] = useState<BridgeError | null>(null)

  useEffect(() => {
    let live = true
    setError(null)
    bridge.compareJob(job.id, view).then(
      (c) => live && setShown(c),
      (raw) => live && setError(toBridgeError(raw)),
    )
    return () => {
      live = false
    }
  }, [bridge, job.id, view])

  return (
    <Dialog open title={<bdi>{job.name}</bdi>} onClose={onClose} width={960} className="sc-compare-dialog" initialFocus=".sc-compare-range">
      {error ? (
        <ErrorNotice error={error} />
      ) : !shown ? (
        <div className="sc-compare-wait">
          <Spinner size={24} />
        </div>
      ) : (
        // Pictures do not mirror: "before" is on the left in every language.
        <div className="sc-compare" dir="ltr" style={{ aspectRatio: `${shown.width} / ${shown.height}`, ['--ratio' as string]: shown.width / shown.height, ['--at' as string]: `${at}%` }}>
          <img src={shown.before} alt="" draggable={false} />
          <img className="sc-compare-after" src={shown.after} alt="" draggable={false} />
          <span className="sc-compare-line" />
          <span className="sc-compare-tag cut-sm" data-side="before">
            {t('Before')}
          </span>
          <span className="sc-compare-tag cut-sm" data-side="after">
            {t('After')}
          </span>
          <input
            className="sc-compare-range"
            type="range"
            min={0}
            max={100}
            value={at}
            aria-label={t('How much of the original is shown')}
            onChange={(e) => setAt(e.target.valueAsNumber)}
          />
        </div>
      )}
      <DialogActions
        start={
          <Segments<View>
            label={t('View')}
            value={view}
            onChange={setView}
            options={[
              { value: 'fit', label: t('Whole image') },
              { value: 'detail', label: t('Detail') },
            ]}
          />
        }
        buttons={[
          <Button key="folder" onClick={onReveal}>
            {t('Show in folder')}
          </Button>,
          <Button key="close" variant="primary" onClick={onClose}>
            {t('Close')}
          </Button>,
        ]}
      />
    </Dialog>
  )
}
