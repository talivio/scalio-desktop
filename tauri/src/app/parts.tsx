import { useId, type ReactNode } from 'react'
import { Button, IconAlert, IconCheck, IconInfo, useT } from '@talivio/shell'
import type { BridgeError } from '../bridge'
import { errorText } from '../l10n/messages'

export function Notice({
  tone,
  children,
  action,
  live = true,
}: {
  tone: 'info' | 'success' | 'warning' | 'danger'
  children: ReactNode
  action?: ReactNode
  live?: boolean
}) {
  const Icon = tone === 'success' ? IconCheck : tone === 'info' ? IconInfo : IconAlert
  return (
    <div className="sc-notice cut-sm" data-tone={tone} role={!live ? undefined : tone === 'danger' ? 'alert' : 'status'}>
      <Icon size={18} />
      <div className="sc-notice-text">{children}</div>
      {action}
    </div>
  )
}

/** A failure with the one action that helps. */
export function ErrorNotice({ error, onRetry }: { error: BridgeError; onRetry?: () => void }) {
  const t = useT()
  const action = onRetry && (
    <Button compact onClick={onRetry}>
      {t('Try again')}
    </Button>
  )
  return (
    <Notice tone="danger" action={action}>
      {errorText(t, error.code)}
    </Notice>
  )
}

/** One of 2–4 choices, as buttons side by side; arrow keys move between them. */
export function Segments<T extends string>({
  value,
  options,
  onChange,
  labelledBy,
  label,
}: {
  value: T | null
  options: readonly { value: T; label: string }[]
  onChange: (value: T) => void
  labelledBy?: string
  label?: string
}) {
  const name = useId()
  return (
    <div className="sc-segments cut-sm" role="radiogroup" aria-labelledby={labelledBy} aria-label={label}>
      {options.map((o) => (
        <label key={o.value} className="sc-segment">
          <input type="radio" name={name} checked={o.value === value} onChange={() => onChange(o.value)} />
          <span>{o.label}</span>
        </label>
      ))}
    </div>
  )
}
