import type { StartView } from '../app/Main'
import { BridgeError } from './errors'
import type { Bridge, Collected, DropEvent, Events, ImageInfo, Job, JobSpec, UpdateStatus } from './types'

// The app without its Rust side: browser previews (`npm run dev`) and tests.

export interface MockOptions {
  /** Milliseconds a command takes. */
  delay?: number
  /** What the file and folder pickers give. */
  picked?: ImageInfo[]
  jobs?: Job[]
  /** Error code of the engine check. */
  engine?: string | null
  update?: Partial<UpdateStatus> | null
  platform?: 'windows' | 'macos' | 'linux'
  lang?: string
}

export const image = (name: string, width = 1200, height = 800): ImageInfo => ({
  path: `C:\\Photos\\${name}`,
  name,
  bytes: width * height,
  width,
  height,
})
export const SAMPLES = [image('harbour.jpg'), image('forest-path.png', 1600, 1067), image('old-portrait.webp', 640, 853)]

export const SPEC: JobSpec = { model: 'photo', size: { kind: 'scale', factor: 2 }, format: 'png', quality: 90 }
export const job = (id: number, more: Partial<Job> = {}): Job => ({
  id,
  name: SAMPLES[id % SAMPLES.length]!.name,
  source: SAMPLES[id % SAMPLES.length]!.path,
  spec: SPEC,
  status: 'queued',
  progress: 0,
  error: null,
  result: null,
  width: 2400,
  height: 1600,
  ...more,
})

const picture = (seed: number, detail: boolean) =>
  `data:image/svg+xml,${encodeURIComponent(
    `<svg xmlns="http://www.w3.org/2000/svg" width="1200" height="800"><filter id="b"><feGaussianBlur stdDeviation="${detail ? 0 : 9}"/></filter><rect width="1200" height="800" fill="hsl(${200 + seed * 40} 55% 72%)"/><g filter="url(#b)"><path d="M0 620 300 260l210 250 160-190 530 480H0z" fill="hsl(${170 + seed * 40} 35% 34%)"/><circle cx="930" cy="190" r="80" fill="#fff4cf"/></g></svg>`,
  )}`

export interface Mock extends Bridge {
  emit<E extends keyof Events>(event: E, payload: Events[E]): void
  drop(event: DropEvent): void
}

export function createMock(options: MockOptions = {}): Mock {
  const { delay = 0, picked = SAMPLES, engine = null, update = null, platform = 'windows' } = options
  let jobs = [...(options.jobs ?? [])]
  let auto = true
  const handlers = new Map<string, Set<(payload: never) => void>>()
  const drops = new Set<(event: DropEvent) => void>()
  const answer = <T>(value: T): Promise<T> => new Promise((resolve) => setTimeout(resolve, delay, value))
  const found = (images: ImageInfo[]): Collected => ({ images, skipped: 0, emptyFolders: 0 })
  const emit: Mock['emit'] = (event, payload) => handlers.get(event)?.forEach((h) => h(payload as never))
  const change = (id: number, more: Partial<Job>) => {
    jobs = jobs.map((j) => (j.id === id ? { ...j, ...more } : j))
    const now = jobs.find((j) => j.id === id)
    if (now) emit('job-changed', now)
  }

  return {
    emit,
    drop: (event) => drops.forEach((h) => h(event)),
    appInfo: () =>
      answer({
        name: 'Scalio',
        id: 'com.talivio.scalio',
        publisher: 'Talivio',
        version: '0.4.0-beta.1',
        channel: 'beta' as const,
        licence: 'MIT License. © 2026 Talivio Technology OÜ.',
        platform,
        forcedLang: options.lang,
        startedAfterUpdate: false,
        appHeader: 'scalio/0.4.0-beta.1 (windows-x86_64)',
      }),
    openUrl: () => answer(null),
    engineStatus: () => (engine ? Promise.reject(new BridgeError(engine)) : answer(null)),
    pickImages: () => answer(found(picked)),
    pickFolder: () => answer(found(picked)),
    inspect: (paths) =>
      answer(found(paths.flatMap((p) => (/\.\w+$/.test(p) ? [{ ...image(p.split(/[\\/]/).pop()!), path: p }] : picked)))),
    thumbnail: (path) => answer(picture(SAMPLES.findIndex((s) => s.path === path) + 1, true)),
    jobs: () => answer(jobs),
    addJobs: (sources, spec) => {
      const first = jobs.reduce((max, j) => Math.max(max, j.id), 0) + 1
      const added = sources.map((source, i) => job(first + i, { source, name: source.split(/[\\/]/).pop()!, spec }))
      jobs = [...jobs, ...added]
      return answer(added)
    },
    cancelJobs: (id) => {
      for (const j of jobs) if ((id === undefined || j.id === id) && (j.status === 'queued' || j.status === 'processing')) change(j.id, { status: 'cancelled' })
      return answer(null)
    },
    clearFinished: () => {
      jobs = jobs.filter((j) => j.status === 'queued' || j.status === 'processing')
      return answer(jobs)
    },
    revealJob: () => answer({ opened: true }),
    compareJob: (id) => answer({ before: picture(id, false), after: picture(id, true), width: 1200, height: 800 }),
    checkUpdate: () =>
      answer({
        current: '0.4.0-beta.1',
        latest: null,
        updateAvailable: update !== null,
        required: false,
        canInstall: true,
        downloadUrl: 'https://talivio.com/',
        notes: null,
        size: 0,
        skipped: false,
        checkFailed: false,
        ...update,
      }),
    updateDownload: () => answer({ version: update?.latest ?? '', size: update?.size ?? 0 }),
    updateInstall: () => answer(null),
    updateSkip: () => answer(null),
    updateSettingsGet: () => answer({ auto }),
    updateSettingsSet: (next) => {
      auto = next
      return answer({ auto })
    },
    createSupportBundle: () => answer({ opened: true }),
    openLogFolder: () => answer({ opened: true }),
    logTail: () => answer('[info] mock log'),
    saveTextFile: () => answer({ saved: true }),
    clientError: () => answer(null),
    quit: () => answer(null),
    stayOpen: () => answer(null),
    on: (event, handler) => {
      const set = handlers.get(event) ?? new Set()
      handlers.set(event, set.add(handler as (payload: never) => void))
      return () => void set.delete(handler as (payload: never) => void)
    },
    onDrop: (handler) => {
      drops.add(handler)
      return () => void drops.delete(handler)
    },
  }
}

/** `?state=queue&lang=ar&window=about&settings=general&engine=engine.no_gpu&update=1` */
export function mockFromUrl(query: URLSearchParams): { bridge: Bridge; start: StartView } {
  const state = query.get('state')
  const jobs =
    state === 'queue'
      ? [
          job(1, { status: 'completed', progress: 100, result: 'C:\\Photos\\forest-path-1.png', width: 3200, height: 2134 }),
          job(2, { status: 'failed', error: 'engine.out_of_memory', width: 2560, height: 3412 }),
          job(3, { status: 'processing', progress: 42 }),
          job(4, { width: 3200, height: 2134 }),
          job(5, { status: 'cancelled' }),
        ]
      : []
  const bridge = createMock({
    delay: 120,
    jobs,
    engine: query.get('engine'),
    lang: query.get('lang') ?? undefined,
    update: query.has('update')
      ? { latest: '0.4.0', size: 38_000_000, required: query.get('update') === 'required', notes: 'Folders can be dropped into the window.' }
      : null,
  })
  return {
    bridge,
    start: {
      window: (query.get('window') as StartView['window']) ?? undefined,
      settings: query.get('settings') ?? undefined,
      images: state === 'images' || state === 'queue' ? SAMPLES : undefined,
      checkAfterMs: query.has('update') ? 300 : undefined,
    },
  }
}
