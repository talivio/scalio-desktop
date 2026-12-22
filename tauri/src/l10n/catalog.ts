import { LANG_KEY, LANGUAGES } from '@talivio/shell'

const loaders = import.meta.glob<{ messages: Record<string, string> }>('../locales/*/messages.po')

export async function loadAppCatalog(lang: string): Promise<Record<string, string>> {
  const load = loaders[`../locales/${lang}/messages.po`] ?? loaders['../locales/en/messages.po']
  return (await load!()).messages
}

/** Where the app before the shared shell kept its language. */
export const OLD_LANG_KEY = 'scalio.language'

/** First start on the shared shell: keep the language chosen in the old app. */
export function takeOverLanguage(storage: Pick<Storage, 'getItem' | 'setItem'> = localStorage): void {
  try {
    if (storage.getItem(LANG_KEY) !== null) return
    const old = storage.getItem(OLD_LANG_KEY)
    if (old && LANGUAGES.some((l) => l.code === old)) storage.setItem(LANG_KEY, old)
  } catch {
    // Storage is unavailable: the system language applies.
  }
}
