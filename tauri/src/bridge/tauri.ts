import { invoke } from '@tauri-apps/api/core'
import { listen } from '@tauri-apps/api/event'
import { getCurrentWebview } from '@tauri-apps/api/webview'
import { toBridgeError } from './errors'
import type { Bridge } from './types'

async function call<T>(command: string, args?: Record<string, unknown>): Promise<T> {
  try {
    return await invoke<T>(command, args)
  } catch (e) {
    throw toBridgeError(e)
  }
}

export const tauriBridge: Bridge = {
  appInfo: () => call('app_info'),
  openUrl: (url) => call('open_url', { url }),
  engineStatus: () => call('engine_status'),
  pickImages: (kind) => call('pick_images', { kind }),
  pickFolder: () => call('pick_folder'),
  inspect: (paths) => call('inspect', { paths }),
  thumbnail: (path) => call('thumbnail', { path }),
  jobs: () => call('jobs'),
  addJobs: (sources, spec) => call('add_jobs', { sources, spec }),
  cancelJobs: (id) => call('cancel_jobs', { id: id ?? null }),
  clearFinished: () => call('clear_finished'),
  revealJob: (id) => call('reveal_job', { id }),
  compareJob: (id, view) => call('compare_job', { id, view }),
  checkUpdate: () => call('check_update'),
  updateDownload: () => call('update_download'),
  updateInstall: () => call('update_install'),
  updateSkip: (version) => call('update_skip', { version }),
  updateSettingsGet: () => call('update_settings_get'),
  updateSettingsSet: (auto) => call('update_settings_set', { auto }),
  createSupportBundle: () => call('create_support_bundle'),
  openLogFolder: () => call('open_log_folder'),
  logTail: () => call('log_tail'),
  saveTextFile: (suggestedName, text) => call('save_text_file', { suggestedName, text }),
  clientError: (message) => call('client_error', { message }),
  quit: () => call('quit'),
  stayOpen: () => call('stay_open'),
  on: (event, handler) => {
    const off = listen(event, (e) => handler(e.payload as never))
    return () => void off.then((f) => f())
  },
  onDrop: (handler) => {
    const off = getCurrentWebview().onDragDropEvent(({ payload }) => {
      if (payload.type === 'drop') handler({ type: 'drop', paths: payload.paths })
      else handler({ type: payload.type === 'leave' ? 'leave' : 'over' })
    })
    return () => void off.then((f) => f())
  },
}
