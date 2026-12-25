import path from 'node:path'
import tailwindcss from '@tailwindcss/vite'
import react from '@vitejs/plugin-react'
import { defineConfig } from 'vite'
import { configDefaults } from 'vitest/config'

// https://vite.dev/config/
export default defineConfig(({mode})=>({
  base:mode==="desktop"?"./":"/",
  plugins: [react(), tailwindcss(),{
    name:'desktop-module-inventory',
    generateBundle(){
      if(mode==='desktop')this.emitFile({type:'asset',fileName:'desktop-modules.json',source:JSON.stringify([...this.getModuleIds()].map(id=>id.replaceAll('\\','/')))})
    },
  }],
  // A test waits with `until` (10 s); under a busy CPU the default 5 s per test
  // cut tests short that would have passed.
  // `performance/` holds node:test files run with `node --test`, not vitest suites.
  test: {
    testTimeout: 30_000, exclude: [...configDefaults.exclude, 'performance/**'],
    setupFiles: ['./src/test/no-network.ts'],
    // A frame a page draws would be loaded for real, from the daemon's default address: the
    // program the person is working in. No test needs what is inside one.
    environmentOptions: { happyDOM: { settings: { disableIframePageLoading: true } } },
  },
  resolve: {
    alias: {
      '@': path.resolve(import.meta.dirname, './src'),
    },
  },
}))
