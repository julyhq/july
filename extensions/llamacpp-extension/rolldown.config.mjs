
import { defineConfig } from 'rolldown'
import pkgJson from './package.json' with { type: 'json' }
import settingJson from './settings.json' with { type: 'json' }

export default defineConfig({
  input: 'src/index.ts',
  output: {
    format: 'esm',
    file: 'dist/index.js',
  },
  platform: 'browser',
  // Rolldown 1.x reads define from transform; a top-level define is
  // ignored without a warning and leaves the names undefined at runtime.
  transform: {
    define: {
      SETTINGS: JSON.stringify(settingJson),
      ENGINE: JSON.stringify(pkgJson.engine),
      IS_WINDOWS: JSON.stringify(process.platform === 'win32'),
      IS_MAC: JSON.stringify(process.platform === 'darwin'),
      IS_LINUX: JSON.stringify(process.platform === 'linux'),
    },
  },
})
