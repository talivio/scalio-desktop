export type Platform = 'windows' | 'macos' | 'linux'

export interface AppInfo {
  name: string
  id: string
  publisher: string
  version: string
  channel: 'stable' | 'beta'
  licence: string
  platform: Platform
  forcedLang?: string
  startedAfterUpdate: boolean
  appHeader: string
}

export type Model = 'photo' | 'drawing'
export type Format = 'png' | 'jpeg' | 'webp'
export type Preset = 'hero' | 'card' | 'instagram' | 'openGraph'
export type Size = { kind: 'scale'; factor: number } | { kind: 'width'; pixels: number } | { kind: 'preset'; preset: Preset }

export interface JobSpec {
  model: Model
  size: Size
  format: Format
  /** 1–100; JPEG and WebP only. */
  quality: number
}

export interface ImageInfo {
  path: string
  name: string
  bytes: number
  /** 0 × 0 when the header could not be read. */
  width: number
  height: number
}

export interface Collected {
  images: ImageInfo[]
  /** Given files that are not images Scalio can read. */
  skipped: number
  emptyFolders: number
}

export type JobStatus = 'queued' | 'processing' | 'completed' | 'failed' | 'cancelled'

export interface Job {
  id: number
  name: string
  source: string
  spec: JobSpec
  status: JobStatus
  /** 0–100 while processing. */
  progress: number
  error: string | null
  result: string | null
  /** Size of the result. */
  width: number
  height: number
}

export type View = 'fit' | 'detail'

export interface Comparison {
  before: string
  after: string
  width: number
  height: number
}

export interface UpdateStatus {
  current: string
  latest: string | null
  updateAvailable: boolean
  required: boolean
  canInstall: boolean
  downloadUrl: string | null
  notes: string | null
  size: number
  skipped: boolean
  checkFailed: boolean
}

export interface Events {
  'job-changed': Job
  /** The window should close while jobs are running. */
  'close-requested': null
  'update-progress': { done: number; total: number | null }
}

export type DropEvent = { type: 'over' } | { type: 'leave' } | { type: 'drop'; paths: string[] }

export interface Bridge {
  appInfo(): Promise<AppInfo>
  openUrl(url: string): Promise<unknown>
  engineStatus(): Promise<unknown>
  pickImages(kind: string): Promise<Collected>
  pickFolder(): Promise<Collected>
  /** Dropped files and folders. */
  inspect(paths: string[]): Promise<Collected>
  /** A data: URL. */
  thumbnail(path: string): Promise<string>
  jobs(): Promise<Job[]>
  addJobs(sources: string[], spec: JobSpec): Promise<Job[]>
  /** Without an id: everything that is not over. */
  cancelJobs(id?: number): Promise<unknown>
  clearFinished(): Promise<Job[]>
  revealJob(id: number): Promise<{ opened: boolean }>
  compareJob(id: number, view: View): Promise<Comparison>
  checkUpdate(): Promise<UpdateStatus>
  updateDownload(): Promise<{ version: string; size: number }>
  updateInstall(): Promise<unknown>
  updateSkip(version: string): Promise<unknown>
  updateSettingsGet(): Promise<{ auto: boolean }>
  updateSettingsSet(auto: boolean): Promise<{ auto: boolean }>
  createSupportBundle(): Promise<{ opened: boolean }>
  openLogFolder(): Promise<{ opened: boolean }>
  logTail(): Promise<string>
  saveTextFile(suggestedName: string, text: string): Promise<{ saved: boolean }>
  clientError(message: string): Promise<unknown>
  /** Ends the app; running jobs are stopped. */
  quit(): Promise<unknown>
  /** The close request was turned down. */
  stayOpen(): Promise<unknown>
  on<E extends keyof Events>(event: E, handler: (payload: Events[E]) => void): () => void
  onDrop(handler: (event: DropEvent) => void): () => void
}
