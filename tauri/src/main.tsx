import { StrictMode } from 'react'
import { createRoot } from 'react-dom/client'
import { isTauri } from '@talivio/shell'
import { App } from './App'
import { tauriBridge } from './bridge/tauri'
import { takeOverLanguage } from './l10n/catalog'
import { limitContextMenu } from './app/contextMenu'

const root = createRoot(document.getElementById('root')!, {
  // Errors a crash screen catches never reach window.onerror.
  onCaughtError: (e) => {
    if (isTauri()) void tauriBridge.clientError(e instanceof Error ? (e.stack ?? e.message) : 'render error').catch(() => {})
  },
})

if (import.meta.env.DEV && !isTauri()) {
  void import('./bridge/mock').then(({ mockFromUrl }) => {
    const { bridge, start } = mockFromUrl(new URLSearchParams(location.search))
    root.render(<App bridge={bridge} start={start} noSplash />)
  })
} else {
  takeOverLanguage()
  if (import.meta.env.PROD) limitContextMenu()
  root.render(
    <StrictMode>
      <App bridge={tauriBridge} />
    </StrictMode>,
  )
}
