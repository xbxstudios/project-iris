// Without this the Home Screen app shows a blank page while the PC is off. It stores nothing.
'use strict'
const OFFLINE = `<!doctype html><html lang="en"><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1,viewport-fit=cover"><meta name="color-scheme" content="dark"><title>{{APP}}</title>
<style>body{margin:0;height:100dvh;box-sizing:border-box;display:flex;flex-direction:column;padding:24px 24px calc(env(safe-area-inset-bottom) + 24px);background:radial-gradient(90% 46% at 50% 34%,rgba(124,77,255,.2),transparent 72%) #000;color:#f2f2f4;font:17px/1.45 -apple-system,system-ui,sans-serif;text-align:center;-webkit-user-select:none;user-select:none}
main{flex:1;display:grid;align-content:center;gap:12px;max-width:24em;margin:0 auto}h1{margin:0;font-size:30px;line-height:1.15;letter-spacing:-.022em}p{margin:0;color:#a8a8ad;text-wrap:balance}
button{width:100%;max-width:26em;margin:0 auto;min-height:56px;border:0;border-radius:18px;background:#7c4dff;color:#fff;font:inherit;font-weight:600}</style>
<main role="status"><h1>Can't reach your PC</h1><p>Open {{APP}} on your PC and check that this phone is on the same network. This page connects by itself.</p></main><button onclick="location.reload()">Try again</button>
<script>setInterval(()=>{if(document.visibilityState==='visible')fetch('/api/v1/alive').then(()=>location.reload(),()=>{})},3000)</script></html>`
addEventListener('install', () => skipWaiting())
addEventListener('activate', e => e.waitUntil(clients.claim()))
addEventListener('fetch', e => {
  if (e.request.mode === 'navigate')
    e.respondWith(
      fetch(e.request).catch(() => new Response(OFFLINE, { headers: { 'content-type': 'text/html; charset=utf-8' } })),
    )
})
