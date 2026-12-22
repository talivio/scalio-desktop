import { useEffect, useState } from 'react'
import { I18nProvider, ThemeProvider } from '@talivio/shell'
import { BridgeContext, type AppInfo, type Bridge } from './bridge'
import { Main, type StartView } from './app/Main'
import { loadAppCatalog } from './l10n/catalog'
import './app/fonts.css'
import './app/app.css'

const FALLBACK_INFO: AppInfo = {
  name: 'Scalio',
  id: 'com.talivio.scalio',
  publisher: 'Talivio',
  version: '',
  channel: 'stable',
  licence: '',
  platform: 'windows',
  startedAfterUpdate: false,
  appHeader: 'scalio',
}

export function App({ bridge, start, noSplash }: { bridge: Bridge; start?: StartView; noSplash?: boolean }) {
  // Loaded first: it can force the language.
  const [info, setInfo] = useState<AppInfo | null>(null)
  useEffect(() => {
    bridge.appInfo().then(setInfo, () => setInfo(FALLBACK_INFO))
  }, [bridge])

  useEffect(() => {
    const report = (message: string) => void bridge.clientError(message.slice(0, 2000)).catch(() => {})
    const onError = (e: ErrorEvent) => report(e.error instanceof Error ? (e.error.stack ?? e.message) : e.message)
    const onRejection = (e: PromiseRejectionEvent) => report(e.reason instanceof Error ? (e.reason.stack ?? e.reason.message) : 'unhandled rejection')
    window.addEventListener('error', onError)
    window.addEventListener('unhandledrejection', onRejection)
    return () => {
      window.removeEventListener('error', onError)
      window.removeEventListener('unhandledrejection', onRejection)
    }
  }, [bridge])

  if (!info) return null
  return (
    <ThemeProvider>
      <I18nProvider loadAppCatalog={loadAppCatalog} forcedLang={info.forcedLang ?? null}>
        <BridgeContext value={bridge}>
          <Main info={info} start={start} noSplash={noSplash || info.startedAfterUpdate} />
        </BridgeContext>
      </I18nProvider>
    </ThemeProvider>
  )
}
