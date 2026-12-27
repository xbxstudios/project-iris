// The rules for formatting and linting everything in apps, checks and scripts. The interface's own settings are in apps/desktop.
import { defineConfig } from 'vite-plus'
export default defineConfig({
  fmt: { printWidth: 120, semi: false, singleQuote: true, arrowParens: 'avoid' },
  lint: {
    rules: {
      // `({ rank: _, ...rest }) => rest` leaves something out.
      'no-unused-vars': ['warn', { ignoreRestSiblings: true }],
      // Both are used on purpose here: `a && b()` as a statement, and `while ((x = next()))`.
      'no-unused-expressions': 'off',
      'no-cond-assign': 'off',
    },
  },
})
