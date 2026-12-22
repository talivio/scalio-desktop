import { useCallback, useEffect, useState } from 'react'
import {
  AboutDialog,
  appMenu,
  CrashScreen,
  generalCategory,
  helpMenu,
  IconButton,
  IconClose,
  LaunchSplash,
  platform,
  separator,
  SettingsPage,
  settingsMenuItem,
  ShortcutsDialog,
  TitleBar,
  useConfirm,
  useT,
  type Menu,
} from '@talivio/shell'
import { toBridgeError, useBridge, type AppInfo, type BridgeError, type Collected, type ImageInfo } from '../bridge'
import { FeedbackHost, ReportBugHost } from '../features/support/ReportHosts'
import { UpdateHost } from '../features/update/UpdateHost'
import { useUpdater } from '../features/update/useUpdater'
import { UpscalePage } from '../features/upscale/UpscalePage'
import { useUpscaler } from '../features/upscale/useUpscaler'
import { errorText } from '../l10n/messages'
import { ScalioMark } from './ScalioMark'

type Window = 'about' | 'shortcuts' | 'bug' | 'feedback' | null

export interface StartView {
  window?: Window
  settings?: string
  images?: ImageInfo[]
  /** Wait before the first update check. */
  checkAfterMs?: number
}

export interface MainProps {
  info: AppInfo
  noSplash?: boolean
  start?: StartView
}

export function Main({ info, noSplash = false, start }: MainProps) {
  const t = useT()
  const bridge = useBridge()
  const [splash, setSplash] = useState(!noSplash)
  const [win, setWin] = useState<Window>(start?.window ?? null)
  const [settings, setSettings] = useState<string | null>(start?.settings ?? null)
  const [crash, setCrash] = useState<Error | null>(null)
  const [toast, setToast] = useState<string | null>(null)
  const [confirm, confirmNode] = useConfirm()

  const onError = useCallback((error: BridgeError) => setToast(errorText(t, error.code)), [t])
  const onSkipped = useCallback(
    ({ images, skipped, emptyFolders }: Collected) =>
      setToast(
        skipped > 0
          ? t('{n, plural, one {# file was left out: it is not an image Scalio can read.} other {# files were left out: they are not images Scalio can read.}}', { n: skipped })
          : images.length > 0 || emptyFolders > 1
            ? t('Some folders have no images directly inside.')
            : t('This folder has no images directly inside.'),
      ),
    [t],
  )
  const upscaler = useUpscaler({ images: start?.images, onError, onSkipped })
  const updater = useUpdater({
    firstCheckMs: start?.checkAfterMs,
    blocked: upscaler.running,
    onBlocked: useCallback(() => setToast(t('Images are still being enlarged. Install the update when they are done.')), [t]),
  })

  useEffect(() => {
    if (!toast) return
    const timer = setTimeout(() => setToast(null), 6000)
    return () => clearTimeout(timer)
  }, [toast])

  const { running } = upscaler
  const leave = useCallback(async () => {
    const ok =
      !running ||
      (await confirm({
        title: t('Close Scalio?'),
        message: t('Images are still being enlarged. The ones that are not done yet will be cancelled.'),
        confirmLabel: t('Close Scalio'),
      }))
    await (ok ? bridge.quit() : bridge.stayOpen())
  }, [bridge, confirm, running, t])
  useEffect(() => bridge.on('close-requested', () => void leave()), [bridge, leave])

  const run = (work: Promise<{ opened: boolean }>, done?: string) =>
    void work.then(
      () => done && setToast(done),
      (raw) => onError(toBridgeError(raw)),
    )
  const close = () => setWin(null)
  const pickImages = () => upscaler.pickImages(t('Images'))
  const onAbout = () => setWin('about')
  const onCheckUpdates = () => {
    setWin('about')
    updater.check()
  }
  const onSettings = () => setSettings('general')

  const mac = platform() === 'macos'
  const help = helpMenu({
    appName: 'Scalio',
    onShortcuts: () => setWin('shortcuts'),
    onReportBug: () => setWin('bug'),
    onFeedback: () => setWin('feedback'),
    onCheckUpdates,
    onAbout,
  })
  const about = help.items.slice(-2)
  const menus: Menu[] = [
    ...(mac ? [appMenu({ appName: 'Scalio', onAbout, onCheckUpdates, onSettings })] : []),
    {
      id: 'file',
      label: t('File'),
      items: [
        { id: 'choose-images', label: t('Choose Images…'), shortcut: 'Mod+O', onSelect: pickImages },
        { id: 'choose-folder', label: t('Choose Folder…'), shortcut: 'Mod+Shift+O', onSelect: upscaler.pickFolder },
        separator('file-1'),
        { id: 'enlarge', label: t('Enlarge'), shortcut: 'Mod+Enter', disabled: !upscaler.canStart, onSelect: upscaler.start },
        ...(mac
          ? []
          : [separator('file-2'), settingsMenuItem(onSettings), separator('file-3'), { id: 'exit', label: t('Exit'), onSelect: () => void leave() }]),
      ],
    },
    {
      ...help,
      items: [
        ...help.items.slice(0, -2),
        {
          id: 'support-bundle',
          label: t('Create Support Bundle'),
          onSelect: () => run(bridge.createSupportBundle(), t('The support bundle was created. Its folder is open.')),
        },
        { id: 'log-folder', label: t('Open Log Folder'), onSelect: () => run(bridge.openLogFolder()) },
        ...(mac ? [] : [separator('help-support'), ...about]),
      ],
    },
  ]

  return (
    <div className="tv-shell sc-window">
      <TitleBar appIcon={<ScalioMark size={16} />} menus={menus} title="Scalio" />
      <CrashScreen
        appName="Scalio"
        onReport={(error) => {
          setCrash(error)
          setWin('bug')
        }}
      >
        {settings !== null ? (
          <SettingsPage
            key={settings}
            initialCategory={settings}
            onClose={() => setSettings(null)}
            categories={[generalCategory({ updates: { auto: updater.auto, onAutoChange: updater.setAuto, channel: info.channel } })]}
          />
        ) : (
          <UpscalePage upscaler={upscaler} onPickImages={pickImages} onReveal={(job) => run(bridge.revealJob(job.id))} />
        )}
      </CrashScreen>

      <AboutDialog
        open={win === 'about'}
        onClose={close}
        appName="Scalio"
        icon={<ScalioMark size={64} />}
        tagline={t('Enlarges photos and drawings on your own computer, free and without an account.')}
        version={info.version}
        licence="MIT"
        channel={info.channel}
        update={updater.about}
        onCheckUpdates={updater.check}
        onInstallUpdate={() => {
          close()
          updater.show()
        }}
        onOpenLink={(url) => void bridge.openUrl(url).catch(() => {})}
      />
      <ShortcutsDialog open={win === 'shortcuts'} onClose={close} />
      <ReportBugHost
        open={win === 'bug'}
        crash={crash}
        info={info}
        onClose={() => {
          close()
          setCrash(null)
        }}
      />
      <FeedbackHost open={win === 'feedback'} info={info} onClose={close} />
      <UpdateHost updater={updater} version={info.version} />
      {confirmNode}
      <div className="sc-toast-live" role="status">
        {toast && (
          <div className="sc-toast cut lift">
            <span>{toast}</span>
            <IconButton compact label={t('Close')} onClick={() => setToast(null)}>
              <IconClose size={16} />
            </IconButton>
          </div>
        )}
      </div>
      {splash && <LaunchSplash name="Scalio" mark={<ScalioMark size={72} />} onDone={() => setSplash(false)} />}
    </div>
  )
}
