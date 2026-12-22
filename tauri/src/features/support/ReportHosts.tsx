import {
  FeedbackDialog,
  isTauri,
  ReportBugDialog,
  reportToText,
  sendDesktopReport,
  useLanguage,
  useT,
  type ReportAttachment,
  type ReportKind,
} from '@talivio/shell'
import { fetch as tauriFetch } from '@tauri-apps/plugin-http'
import { useBridge, type AppInfo, type Bridge } from '../../bridge'

const datedName = (name: string) => `${name}-${new Date().toISOString().slice(0, 10)}.txt`

// Reports go without a token: they are anonymous by design.
// talivio.com answers without CORS headers, so the app sends them from Rust.
function useSend(info: AppInfo) {
  const { lang } = useLanguage()
  return (kind: ReportKind, message: string, attachments: ReportAttachment[] = []) =>
    sendDesktopReport(
      { kind, message, locale: lang === 'pseudo' ? undefined : lang, attachments },
      { fetch: isTauri() ? tauriFetch : (input, init) => fetch(input, init), appHeader: info.appHeader },
    )
}

const save = async (bridge: Bridge, name: string, text: string) => (await bridge.saveTextFile(datedName(name), text)).saved

export function ReportBugHost({ open, onClose, info, crash }: { open: boolean; onClose: () => void; info: AppInfo; crash: Error | null }) {
  const t = useT()
  const bridge = useBridge()
  const send = useSend(info)
  const gather = async (): Promise<ReportAttachment[]> => {
    const items: ReportAttachment[] = [
      {
        id: 'system',
        label: t('App and system version'),
        summary: `${info.version} · ${info.platform}`,
        content: [`${info.name} ${info.version} (${info.channel})`, info.platform, navigator.userAgent].join('\n'),
      },
    ]
    const log = await bridge.logTail().catch(() => '')
    if (log) items.push({ id: 'log', label: t('Recent app log'), content: log })
    return items
  }
  return (
    <ReportBugDialog
      open={open}
      onClose={onClose}
      gather={gather}
      crash={crash ?? undefined}
      onSave={async (r) => save(bridge, 'scalio-bug-report', await reportToText(r))}
      onSend={(r) => send(crash ? 'crash' : 'bug', r.text, r.attachments)}
    />
  )
}

export function FeedbackHost({ open, onClose, info }: { open: boolean; onClose: () => void; info: AppInfo }) {
  const bridge = useBridge()
  const send = useSend(info)
  // Neither Send nor Save carries a screenshot, so none is offered.
  return (
    <FeedbackDialog
      open={open}
      onClose={onClose}
      screenshot={false}
      onSave={(f) => save(bridge, 'scalio-feedback', f.text)}
      onSend={(f) => send('feedback', f.text)}
    />
  )
}
