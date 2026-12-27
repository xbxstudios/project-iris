// Puts the phone page's script, apps/phone/src, into one file. The app embeds it in the page together with the style.
import { defineConfig } from 'vite-plus'
export default defineConfig({
  root: '../phone',
  clearScreen: false,
  build: {
    target: 'safari16',
    minify: false,
    lib: { entry: 'src/main.ts', formats: ['es'], fileName: () => 'phone.js' },
    // The page runs it as a plain script. Those are only strict when they say so, and a `var` there would overwrite the
    // window's own names, like `status`.
    rolldownOptions: { output: { banner: "'use strict'", topLevelVar: false } },
  },
})
