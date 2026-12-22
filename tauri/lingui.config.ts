import { defineConfig } from '@lingui/cli'
import { formatter } from '@lingui/format-po'

// English text is the message key (shell README §6). Catalog order = shell §6.
export default defineConfig({
  sourceLocale: 'en',
  locales: ['en', 'tr', 'et', 'de', 'ar', 'es', 'fi', 'fr', 'pl', 'pseudo'],
  pseudoLocale: 'pseudo',
  fallbackLocales: { default: 'en' },
  catalogs: [{ path: '<rootDir>/src/locales/{locale}/messages', include: ['src'] }],
  format: formatter({ lineNumbers: false }),
})
