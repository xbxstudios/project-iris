// The OBS feed with the real app and encoder, watched by a second page the way a Browser Source would.
import { page } from './cdp.mjs'
export default async ({ ph, st, cmd, ok, sleep, port }) => {
  const wait = async (f, ms = 12000) => {
    const t = Date.now()
    while (Date.now() - t < ms) {
      const v = await f()
      if (v) return v
      await sleep(60)
    }
    return null
  }
  ok('feed is off at first', !(await st()).feed)
  await cmd({ do: 'feed', on: true })
  const url = await wait(async () => (await st()).feed)
  ok('feed has a loopback address', url?.startsWith('http://127.0.0.1:'), url)
  ok('the address without its key is refused', (await fetch(new URL('/', url))).status === 403)
  // In a window of its own. A tab would put the phone's page in the background, and that pauses its camera.
  const open = async () => {
    const { targetId } = await ph.send('Target.createTarget', { url, newWindow: true })
    return page(`ws://127.0.0.1:${port + 1001}/devtools/page/${targetId}`)
  }
  const o = await open(),
    px = () =>
      o.ev(
        '(()=>{const d=ctx.getImageData(0,0,canvas.width,canvas.height).data;let lit=0,see=0;for(let i=0;i<d.length;i+=4096){see+=d[i+3]>0;lit+=d[i]+d[i+1]+d[i+2]>60}return{w:canvas.width,h:canvas.height,lit,see}})()',
      )
  let v = await wait(async () => {
    const x = await px()
    return x.lit > 10 && x
  })
  ok('shows the picture in full size', v?.w === 1920 && v.h === 1080, JSON.stringify(v))
  ok('the app knows it is watched', (await st()).feedWatched)
  ok('the phone is still live', (await st()).phase === 'live')
  await o.ev(
    'window.n=0;window.d0=draw;ctx.drawImage=new Proxy(ctx.drawImage,{apply(f,t,a){window.n++;return Reflect.apply(f,t,a)}})',
  )
  await sleep(3000)
  const n = await o.ev('n')
  ok('keeps up with the camera', n > 60, `${n} pictures in 3 s`)
  await ph.ev('ws.close()')
  ok('see-through while the phone is gone', await wait(async () => (await px()).see === 0))
  ok('comes back with it', await wait(async () => (await px()).lit > 10))
  await cmd({ do: 'feed', on: false })
  ok('off ends it', await wait(async () => !(await st()).feedWatched && (await px()).see === 0))
  await cmd({ do: 'feed', on: true })
  ok('the same address again', await wait(async () => (await st()).feed === url))
  ok('OBS returns by itself', await wait(async () => (await px()).lit > 10))
  ok('no script errors in the feed', !o.errors.length, o.errors.join())
}
