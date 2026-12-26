import { createRoot } from 'react-dom/client'
import { App } from './app'
import './app.css'
// Keyboard actions respond without motion; the pointer brings motion back.
const root = document.documentElement
addEventListener('keydown', () => root.dataset.instant = '', true)
for (const t of ['pointerdown', 'pointermove']) addEventListener(t, () => delete root.dataset.instant, true)
addEventListener('contextmenu', e => { if (!(e.target as Element).closest('input,code')) e.preventDefault() })
createRoot(document.getElementById('root')!).render(<App />)
