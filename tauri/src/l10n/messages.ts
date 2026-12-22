import type { TFunction } from '@talivio/shell'

/** Sentence for the code of a failed command or job. An unknown code gets the generic one. */
export function errorText(t: TFunction, code: string): string {
  switch (code) {
    case 'busy':
      return t('Scalio is still working on something else. Wait until it finishes, then try again.')
    case 'engine.missing':
    case 'engine.models_missing':
      return t('Parts of Scalio are missing on this computer. Install Scalio again.')
    case 'engine.no_gpu':
      return t('No graphics card that Scalio can use was found. Update the graphics driver, then try again.')
    case 'engine.out_of_memory':
      return t('The graphics card ran out of memory. Choose a smaller size, or close other programs that use it.')
    case 'engine.failed':
      return t('The image could not be enlarged. The app log has the details.')
    case 'source.missing':
      return t('The image is no longer there. It was moved, renamed or deleted.')
    case 'source.unreadable':
      return t('This file cannot be read as an image. It may be damaged.')
    case 'output.too_large':
      return t('The result would be too large for this format. Choose a smaller size or PNG.')
    case 'output.write_failed':
      return t('The result could not be saved next to the original. Check the free space and whether you may write there.')
    case 'job.bad_settings':
      return t('These settings do not work. Check the size and the quality.')
    case 'network.unreachable':
    case 'network.setup_failed':
      return t('No connection to Talivio. Check your internet connection and try again.')
    case 'storage.write_failed':
      return t('Scalio could not save its data on this computer. Check the free space and try again.')
    default:
      return t('Something went wrong. Try again, and report it if it keeps happening.')
  }
}
