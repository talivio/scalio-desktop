import { UpdateDialog } from '@talivio/shell'
import { useBridge } from '../../bridge'
import type { Updater } from './useUpdater'

export function UpdateHost({ updater, version }: { updater: Updater; version: string }) {
  const bridge = useBridge()
  const { offer } = updater
  if (!offer?.latest) return null
  return (
    <UpdateDialog
      open={updater.open}
      appName="Scalio"
      currentVersion={offer.current || version}
      newVersion={offer.latest}
      notes={offer.notes ?? undefined}
      size={offer.size ?? undefined}
      mandatory={offer.required}
      state={updater.phase}
      onInstall={updater.install}
      onLater={updater.later}
      onSkip={updater.skip}
      onQuit={() => void bridge.quit()}
      onCancel={updater.cancelDownload}
      onRetry={updater.install}
      onOpenLink={(url) => void bridge.openUrl(url).catch(() => {})}
    />
  )
}
