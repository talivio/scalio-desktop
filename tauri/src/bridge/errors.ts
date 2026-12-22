/** A failed command: a stable code that the page translates. */
export class BridgeError extends Error {
  readonly code: string
  readonly status?: number

  constructor(code: string, status?: number) {
    super(code)
    this.name = 'BridgeError'
    this.code = code
    this.status = status
  }
}

/** Anything a command can reject with, as a BridgeError. */
export function toBridgeError(raw: unknown): BridgeError {
  if (raw instanceof BridgeError) return raw
  if (raw && typeof raw === 'object' && typeof (raw as { code?: unknown }).code === 'string') {
    const e = raw as { code: string; status?: unknown }
    return new BridgeError(e.code, typeof e.status === 'number' ? e.status : undefined)
  }
  return new BridgeError('unknown')
}
