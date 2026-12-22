import { mkdirSync, realpathSync, writeFileSync } from 'node:fs'
import { defineConfig } from 'vitest/config'
import react from '@vitejs/plugin-react'
import { lingui } from '@lingui/vite-plugin'

// The shared Talivio desktop shell is used by source; scripts/link-kit.mjs links it.
const kit = realpathSync(new URL('./vendor/talivio-desktop', import.meta.url)).replace(/\\/g, '/')

// Names the npm packages that end up in the build, for scripts/licenses.mjs.
const bundledPackages = {
  name: 'bundled-packages',
  apply: 'build' as const,
  generateBundle(this: { getModuleIds(): Iterable<string> }) {
    const names = new Set<string>()
    for (const id of this.getModuleIds()) {
      const found = /.*\/node_modules\/((?:@[^/]+\/)?[^/]+)\//.exec(id.replace(/\\/g, '/'))
      if (found) names.add(found[1])
    }
    mkdirSync('build', { recursive: true })
    writeFileSync('build/bundled-packages.json', JSON.stringify([...names].sort(), null, 2))
  },
}

export default defineConfig({
  plugins: [react(), lingui(), bundledPackages],
  clearScreen: false,
  resolve: {
    alias: {
      '@talivio/shell': `${kit}/design/shell/react/src`,
      '@talivio/tokens.css': `${kit}/design/tokens/tokens.css`,
    },
    dedupe: ['react', 'react-dom', '@lingui/core', '@lingui/react', '@tauri-apps/api'],
  },
  server: { port: 1450, strictPort: true, fs: { allow: ['.', kit] }, watch: { ignored: ['**/src-tauri/**'] } },
  envPrefix: ['VITE_', 'TAURI_'],
  build: { target: 'es2022', sourcemap: false },
  test: { environment: 'jsdom', include: ['src/**/*.test.{ts,tsx}'], setupFiles: ['src/test/setup.ts'] },
})
