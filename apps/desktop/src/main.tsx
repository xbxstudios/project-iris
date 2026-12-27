import { createRoot } from 'react-dom/client'
import { App } from './app'
import './app.css'
// Keyboard actions respond without motion; the pointer brings motion back.
const root = document.documentElement
let calm = 0
const instant = () => {
  root.dataset.instant = ''
  clearTimeout(calm)
  calm = window.setTimeout(() => delete root.dataset.instant, 200)
}
addEventListener('keydown', instant, true)
instant() // the first screen is simply there
for (const t of ['pointerdown', 'pointermove']) addEventListener(t, () => delete root.dataset.instant, true)
addEventListener('contextmenu', e => {
  if (!(e.target as Element).closest('input,code')) e.preventDefault()
})
createRoot(document.getElementById('root')!).render(<App />)
