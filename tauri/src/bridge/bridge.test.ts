import { beforeEach, describe, expect, it, vi } from 'vitest'
import { invoke } from '@tauri-apps/api/core'
import type { TFunction } from '@talivio/shell'
import { errorText } from '../l10n/messages'
import { BridgeError, toBridgeError } from './errors'
import { SPEC } from './mock'
import { tauriBridge } from './tauri'

vi.mock('@tauri-apps/api/core', () => ({ invoke: vi.fn() }))
vi.mock('@tauri-apps/api/event', () => ({ listen: vi.fn() }))
vi.mock('@tauri-apps/api/webview', () => ({ getCurrentWebview: vi.fn() }))
const t = ((id: string) => id) as TFunction

beforeEach(() => {
  vi.mocked(invoke).mockReset()
})

describe('bridge errors', () => {
  it('keeps code and status of a rejected command', async () => {
    vi.mocked(invoke).mockRejectedValue({ code: 'source.missing', status: 500 })
    const error = await tauriBridge.thumbnail('a.png').catch((e: unknown) => e)
    expect(error).toBeInstanceOf(BridgeError)
    expect(error).toMatchObject({ code: 'source.missing', status: 500 })
  })

  it('turns anything else into "unknown"', () => {
    for (const raw of ['text', null, undefined, new Error('boom'), { code: 7 }]) expect(toBridgeError(raw).code).toBe('unknown')
  })

  it('has an own sentence for every code of the engine', () => {
    const generic = errorText(t, 'something_new')
    const codes = ['engine.missing', 'engine.no_gpu', 'engine.out_of_memory', 'engine.failed', 'source.missing', 'source.unreadable']
    const texts = [...codes, 'output.too_large', 'output.write_failed', 'job.bad_settings', 'busy'].map((code) => errorText(t, code))
    expect(new Set([generic, ...texts]).size).toBe(texts.length + 1)
  })
})

it('calls the commands with the names the Rust side has', async () => {
  vi.mocked(invoke).mockResolvedValue(null)
  await tauriBridge.addJobs(['a.png'], SPEC)
  await tauriBridge.cancelJobs()
  await tauriBridge.cancelJobs(3)
  await tauriBridge.compareJob(3, 'detail')
  expect(vi.mocked(invoke).mock.calls).toEqual([
    ['add_jobs', { sources: ['a.png'], spec: SPEC }],
    ['cancel_jobs', { id: null }],
    ['cancel_jobs', { id: 3 }],
    ['compare_job', { id: 3, view: 'detail' }],
  ])
})
