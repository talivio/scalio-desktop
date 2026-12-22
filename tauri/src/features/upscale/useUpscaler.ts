import { useCallback, useEffect, useState } from 'react'
import { toBridgeError, useBridge, type BridgeError, type Collected, type ImageInfo, type Job, type JobSpec } from '../../bridge'
import { DEFAULT_SPEC, validSpec } from './spec'

export interface Upscaler {
  /** Chosen, not yet in the queue. */
  images: ImageInfo[]
  jobs: Job[]
  spec: JobSpec
  setSpec: (spec: JobSpec) => void
  engineError: BridgeError | null
  checkEngine: () => void
  /** Something is dragged over the window. */
  dragging: boolean
  /** Reading what was picked or dropped. */
  reading: boolean
  running: boolean
  canStart: boolean
  pickImages: (kind: string) => void
  pickFolder: () => void
  removeImage: (path: string) => void
  clearImages: () => void
  start: () => void
  cancel: (id?: number) => void
  clearFinished: () => void
}

export const isOver = (job: Job) => job.status !== 'queued' && job.status !== 'processing'

export interface UpscalerOptions {
  images?: ImageInfo[]
  onError: (error: BridgeError) => void
  /** Something that was given is not an image, or a folder holds none. */
  onSkipped: (found: Collected) => void
}

export function useUpscaler({ images: first = [], onError, onSkipped }: UpscalerOptions): Upscaler {
  const bridge = useBridge()
  const [images, setImages] = useState(first)
  const [jobs, setJobs] = useState<Job[]>([])
  const [spec, setSpec] = useState(DEFAULT_SPEC)
  const [engineError, setEngineError] = useState<BridgeError | null>(null)
  const [dragging, setDragging] = useState(false)
  const [reading, setReading] = useState(false)
  const [starting, setStarting] = useState(false)

  const fail = useCallback((raw: unknown) => onError(toBridgeError(raw)), [onError])

  const take = useCallback(
    (work: Promise<Collected>) => {
      setReading(true)
      work
        .then((found) => {
          setImages((old) => [...old, ...found.images.filter((image) => !old.some((o) => o.path === image.path))])
          if (found.skipped || found.emptyFolders) onSkipped(found)
        })
        .catch(fail)
        .finally(() => setReading(false))
    },
    [fail, onSkipped],
  )

  // An event can overtake the answer of the command that made the job, so known jobs are never put back.
  const learn = (list: Job[]) => setJobs((old) => [...old, ...list.filter((job) => !old.some((o) => o.id === job.id))].sort((a, b) => a.id - b.id))

  useEffect(() => {
    const off = bridge.on('job-changed', (job) =>
      setJobs((old) => (old.some((o) => o.id === job.id) ? old.map((o) => (o.id === job.id ? job : o)) : [...old, job].sort((a, b) => a.id - b.id))),
    )
    bridge.jobs().then(learn, () => {})
    return off
  }, [bridge])

  useEffect(
    () =>
      bridge.onDrop((event) => {
        setDragging(event.type === 'over')
        if (event.type === 'drop' && event.paths.length) take(bridge.inspect(event.paths))
      }),
    [bridge, take],
  )

  const checkEngine = useCallback(() => {
    bridge.engineStatus().then(
      () => setEngineError(null),
      (raw) => {
        const error = toBridgeError(raw)
        // Another check is running and will answer.
        if (error.code !== 'busy') setEngineError(error)
      },
    )
  }, [bridge])
  useEffect(checkEngine, [checkEngine])

  const canStart = images.length > 0 && validSpec(spec) && !starting
  return {
    images,
    jobs,
    spec,
    setSpec,
    engineError,
    checkEngine,
    dragging,
    reading,
    running: jobs.some((job) => !isOver(job)),
    canStart,
    pickImages: (kind) => take(bridge.pickImages(kind)),
    pickFolder: () => take(bridge.pickFolder()),
    removeImage: (path) => setImages((old) => old.filter((image) => image.path !== path)),
    clearImages: () => setImages([]),
    start: () => {
      if (!canStart) return
      const sources = images.map((image) => image.path)
      setStarting(true)
      bridge
        .addJobs(sources, spec)
        .then((added) => {
          learn(added)
          setImages((old) => old.filter((image) => !sources.includes(image.path)))
        })
        .catch(fail)
        .finally(() => setStarting(false))
    },
    cancel: (id) => void bridge.cancelJobs(id).catch(fail),
    clearFinished: () => void bridge.clearFinished().then(setJobs, fail),
  }
}
