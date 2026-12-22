import { useCallback, useEffect, useRef, useState } from 'react'
import type { UpdatePhase, UpdateStatus as AboutStatus } from '@talivio/shell'
import { toBridgeError, useBridge, type UpdateStatus } from '../../bridge'

const FIRST_CHECK_MS = 10_000
const CHECK_EVERY_MS = 24 * 60 * 60 * 1000

const VERIFY_CODES = new Set([
  'update.hash_mismatch',
  'update.bad_signature',
  'update.no_checksum',
  'update.untrusted_host',
  'update.bad_manifest',
  'update.bad_version',
])

export interface Updater {
  offer: UpdateStatus | null
  open: boolean
  phase: UpdatePhase
  about: AboutStatus
  auto: boolean
  setAuto: (auto: boolean) => void
  /** A check the person asked for: it also offers a version that was skipped or postponed. */
  check: () => void
  show: () => void
  install: () => void
  later: () => void
  skip: () => void
  cancelDownload: () => void
}

export interface UpdaterOptions {
  firstCheckMs?: number
  /** Work is running that the installer would interrupt. */
  blocked: boolean
  onBlocked: () => void
}

export function useUpdater({ firstCheckMs = FIRST_CHECK_MS, blocked, onBlocked }: UpdaterOptions): Updater {
  const bridge = useBridge()
  const [offer, setOffer] = useState<UpdateStatus | null>(null)
  const [open, setOpen] = useState(false)
  const [phase, setPhase] = useState<UpdatePhase>({ phase: 'available' })
  const [about, setAbout] = useState<AboutStatus>({ state: 'idle', checked: false })
  const [auto, setAutoState] = useState(true)
  const postponed = useRef<string | null>(null)
  const download = useRef<Promise<unknown> | null>(null)
  const wanted = useRef(false)

  const run = useCallback(
    async (manual: boolean) => {
      if (manual) setAbout({ state: 'checking' })
      let status: UpdateStatus
      try {
        status = await bridge.checkUpdate()
      } catch {
        if (manual) setAbout({ state: 'error' })
        return
      }
      if (status.checkFailed) {
        if (manual) setAbout({ state: 'error' })
        return
      }
      if (!status.updateAvailable || !status.latest) {
        setAbout({ state: 'idle', checked: true, lastChecked: new Date() })
        return
      }
      const { skipped } = status
      setOffer(status)
      setAbout(skipped && !status.required ? { state: 'skipped', version: status.latest } : { state: 'available', version: status.latest })
      if (status.required || (!manual && !skipped && postponed.current !== status.latest)) {
        if (!download.current) setPhase({ phase: 'available' })
        setOpen(true)
      }
    },
    [bridge],
  )

  useEffect(() => {
    let timer: ReturnType<typeof setTimeout> | undefined
    let live = true
    const tick = async () => {
      const allowed = await bridge.updateSettingsGet().then(
        (s) => s.auto,
        () => true,
      )
      if (!live) return
      if (allowed) await run(false)
      if (live) timer = setTimeout(tick, CHECK_EVERY_MS)
    }
    bridge.updateSettingsGet().then(
      (s) => live && setAutoState(s.auto),
      () => {},
    )
    timer = setTimeout(tick, firstCheckMs)
    return () => {
      live = false
      clearTimeout(timer)
    }
  }, [bridge, run, firstCheckMs])

  useEffect(
    () =>
      bridge.on('update-progress', ({ done, total }) => {
        if (!wanted.current) return
        setPhase(total !== null && done >= total ? { phase: 'verifying' } : { phase: 'downloading', done, total: total ?? 0 })
      }),
    [bridge],
  )

  const setAuto = (next: boolean) => {
    setAutoState(next)
    bridge.updateSettingsSet(next).then(
      (s) => setAutoState(s.auto),
      () => setAutoState(!next),
    )
  }

  const install = async () => {
    if (!offer) return
    if (!offer.canInstall) {
      if (offer.downloadUrl) await bridge.openUrl(offer.downloadUrl).catch(() => {})
      if (!offer.required) setOpen(false)
      return
    }
    if (blocked) {
      onBlocked()
      return
    }
    wanted.current = true
    setPhase({ phase: 'downloading', done: 0, total: offer.size ?? 0 })
    try {
      download.current ??= bridge.updateDownload().finally(() => {
        download.current = null
      })
      await download.current
      if (!wanted.current) return
      setPhase({ phase: 'installing' })
      await bridge.updateInstall()
    } catch (raw) {
      if (!wanted.current) return
      setPhase({ phase: 'failed', reason: VERIFY_CODES.has(toBridgeError(raw).code) ? 'verify' : 'download' })
    }
  }

  return {
    offer,
    open,
    phase,
    about,
    auto,
    setAuto,
    check: () => void run(true),
    show: () => {
      setPhase({ phase: 'available' })
      setOpen(true)
    },
    install: () => void install(),
    later: () => {
      postponed.current = offer?.latest ?? null
      setOpen(false)
    },
    skip: () => {
      if (!offer?.latest) return
      const version = offer.latest
      postponed.current = version
      setOpen(false)
      setAbout({ state: 'skipped', version })
      bridge.updateSkip(version).catch(() => {})
    },
    // There is no command that stops a download: it ends in the background and is not installed.
    cancelDownload: () => {
      wanted.current = false
      setPhase({ phase: 'available' })
      if (!offer?.required) {
        postponed.current = offer?.latest ?? null
        setOpen(false)
      }
    },
  }
}
