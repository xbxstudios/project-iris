// Liquid glass: each surface gets a displacement map of its own rounded outline, so the picture bends at the rim.
// Works in Chromium (Edge, Chrome, WebView2). Elsewhere the surfaces fall back to plain frosted glass.
const canBend=CSS.supports('backdrop-filter','url(#x) blur(1px)')&&/Chrome/.test(navigator.userAgent);let lensId=0;
function bend(n){const w=n.offsetWidth,hh=n.offsetHeight;if(!w||!hh||n._size===w+'x'+hh)return;n._size=w+'x'+hh;
  const q=Math.max(w,hh)>400?.5:1,W=Math.round(w*q),H=Math.round(hh*q),r=Math.min(parseFloat(getComputedStyle(n).borderTopLeftRadius)||0,w/2,hh/2)*q,rim=Math.min(18,w/3,hh/3)*q,c=document.createElement('canvas');c.width=W;c.height=H;const g=c.getContext('2d'),im=g.createImageData(W,H),d=im.data;
  for(let y=0;y<H;y++)for(let x=0;x<W;x++){const px=x+.5-W/2,py=y+.5-H/2,ax=Math.abs(px)-(W/2-r),ay=Math.abs(py)-(H/2-r),ox=Math.max(ax,0),oy=Math.max(ay,0),len=Math.hypot(ox,oy),dist=r-(len+Math.min(Math.max(ax,ay),0)),i=(y*W+x)*4;let nx=0,ny=0;if(len>0){nx=ox/len;ny=oy/len}else if(ax>ay)nx=1;else ny=1;
    const k=dist>=rim?0:(1-Math.max(0,dist)/rim)**2.2;d[i]=128-Math.sign(px)*nx*k*127;d[i+1]=128-Math.sign(py)*ny*k*127;d[i+2]=128;d[i+3]=255}
  g.putImageData(im,0,0);n._lens??='lens'+lensId++;document.getElementById(n._lens)?.remove();
  $('lenses').insertAdjacentHTML('beforeend',`<filter id="${n._lens}" x="0" y="0" width="${w}" height="${hh}" filterUnits="userSpaceOnUse" primitiveUnits="userSpaceOnUse" color-interpolation-filters="sRGB"><feImage href="${c.toDataURL()}" x="0" y="0" width="${w}" height="${hh}" preserveAspectRatio="none" result="m"/><feDisplacementMap in="SourceGraphic" in2="m" scale="52" xChannelSelector="R" yChannelSelector="G"/></filter>`);n.style.setProperty('--lens',`url(#${n._lens})`)}
const lensWatch=canBend?new ResizeObserver(es=>es.forEach(e=>e.target.classList.contains('glass')&&bend(e.target))):null;
function glassOn(n,on=true){n.classList.toggle('glass',on);if(!on){lensWatch?.unobserve(n);n.style.removeProperty('--lens');n._size=''}else lensWatch?.observe(n)}
addEventListener('pointermove',e=>{const n=e.target.closest?.('.glass');if(!n)return;const r=n.getBoundingClientRect();n.style.setProperty('--mx',e.clientX-r.left+'px');n.style.setProperty('--my',e.clientY-r.top+'px')},{passive:true});
addEventListener('blur',()=>win.classList.add('away'));addEventListener('focus',()=>win.classList.remove('away'));
