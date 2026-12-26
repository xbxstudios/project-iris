// The three other directions. They share the state, the video and the controls in app.js.
const val=n=>({Camera:S.lens,Quality:`${S.res} ${S.fps}`,Image:Object.keys(ZERO).some(k=>S[k])||S.mirror||S.turn%360||S.crop!=='Full'?'Edited':'Original',Presets:S.preset})[n];
const inSide=fn=>{const old=reg;reg=sideSyncs;const r=fn();reg=old;return r};

/* A tile or row opens into the full sidebar by growing from its own outline, and closes back into it. */
let source=null;
function outline(){const a=$('side').getBoundingClientRect(),b=source?.isConnected?source.getBoundingClientRect():a;return`inset(${b.top-a.top}px ${a.right-b.right}px ${a.bottom-b.bottom}px ${b.left-a.left}px round 20px)`}
function openDetail(tab,from){source=from;S.tab=tab;show(tab,true);const d=$('detail');if(!d.classList.contains('on')){d.style.transition='none';d.style.clipPath=outline();d.offsetWidth;d.style.transition=''}d.classList.add('on');d.inert=false;$('sideMain').inert=true;d.style.clipPath='inset(0px 0px 0px 0px round 22px)';$('back').focus({preventScroll:true})}
function closeDetail(){const d=$('detail');if(!d.classList.contains('on'))return;d.classList.remove('on');d.inert=true;$('sideMain').inert=false;d.style.clipPath=outline();source?.focus({preventScroll:true})}
$('back').onclick=closeDetail;

/* 3 Tiles */
function tiles(){const open=(tab,label,ic)=>{const v=h('b'),b=h('button',{class:'tile',id:'t-'+tab,'aria-haspopup':'true',onclick:()=>openDetail(tab,b)},h('span',{html:icon(ic),style:'height:20px'}),h('span',{},h('small',{},label),v));
    if(tab==='Presets'){const im=h('img',{src:'scene.svg',alt:''}),u=h('u');b.append(h('span',{class:'pic'},im,u));sideSyncs.add(()=>{im.style.filter=filt(S);u.style.background=tone(S)})}else b.insertAdjacentHTML('beforeend','<svg class="i more" viewBox="0 0 24 24" aria-hidden="true"><path d="M9 5l7 7-7 7"/></svg>');
    const f=()=>v.textContent=val(tab);sideSyncs.add(f);f();return b};
  const flip=(label,ic,get,set,off=()=>null)=>{const v=h('b'),b=h('button',{class:'tile',role:'switch',onclick:()=>{set(!get());after()}},h('span',{html:icon(ic),style:'height:20px'}),h('span',{},h('small',{},label),v)),f=()=>{b.setAttribute('aria-checked',String(get()));b.disabled=!!off();b.title=off()||'';v.textContent=off()?'Not on this lens':get()?'On':'Off'};sideSyncs.add(f);f();return b};
  $('sideMain').append(h('div',{class:'tiles ctl'},open('Camera','Lens',I.Camera),open('Quality','Quality',I.Quality),inSide(()=>slider('zoom','Zoom',()=>LENS[S.lens],.1,1,times)),flip('Torch','<path d="M8 3h8v4l-2 3v10h-4V10L8 7zM8 7h8"/>',()=>S.torch,v=>S.torch=v,()=>S.lens==='Front'?'The front camera has no torch':null),flip('Mirror','<path d="M12 4v16M9 8l-5 8h5zM15 8l5 8h-5z"/>',()=>S.mirror,v=>S.mirror=v),open('Image','Image',I.Image),open('Presets','Preset',I.Presets)),h('div',{class:'foot'},$('stats'),$('actions')))}

/* 4 Dial */
const DIALS={zoom:['Zoom',()=>LENS[S.lens],.1,1,times],...Object.fromEntries(Object.entries(IMG).map(([k,l])=>[k,[l,()=>[-50,50],1,0,signed]]))},PITCH=11;let dial='zoom',spin;
function dialView(){const keys=Object.keys(DIALS),tape=h('div',{class:'tape'}),now=h('div',{class:'now'}),r=h('div',{class:'ruler ctl',role:'slider',tabindex:0,id:'ruler','aria-orientation':'vertical',title:'Drag, scroll or use the arrow keys. Double-click to reset.'},tape,now);let pos=0,built='';
  const conf=()=>DIALS[dial],toPos=v=>{const[,g,st]=conf();return(v-g()[0])/st},lim=()=>{const[,g,st]=conf();return(g()[1]-g()[0])/st};
  const paint=()=>{tape.style.transform=`translateY(${pos*PITCH}px)`};
  const put=p=>{const[,g,st]=conf(),max=lim();pos=p<0?p/3:p>max?max+(p-max)/3:p;const v=+(g()[0]+Math.round(Math.min(max,Math.max(0,p)))*st).toFixed(2);if(v!==S[dial]){S[dial]=v;if(dial in ZERO)S.preset='Custom';sync();video()}paint()};
  const settle=to=>{cancelAnimationFrame(spin);if(calm()){put(to);return}let last=performance.now();const step=t=>{const k=1-Math.exp(-(t-last)/70);last=t;if(Math.abs(to-pos)<.02){pos=to;put(to);spin=0;return}put(pos+(to-pos)*k);spin=requestAnimationFrame(step)};spin=requestAnimationFrame(step)};
  let drag=null;r.addEventListener('pointerdown',e=>{cancelAnimationFrame(spin);spin=0;drag={y:e.clientY,p:pos,h:[[e.timeStamp,e.clientY]]};r.setPointerCapture(e.pointerId)});
  r.addEventListener('pointermove',e=>{if(!drag)return;drag.h.push([e.timeStamp,e.clientY]);if(drag.h.length>5)drag.h.shift();put(drag.p+(e.clientY-drag.y)/PITCH)});
  const up=e=>{if(!drag)return;const a=drag.h[0],b=drag.h.at(-1),fresh=e.timeStamp-b[0]<60,v=fresh&&b[0]>a[0]?(b[1]-a[1])/(b[0]-a[0]):0;drag=null;settle(Math.round(Math.min(lim(),Math.max(0,pos+v*120/PITCH))))};r.addEventListener('pointerup',up);r.addEventListener('pointercancel',up);
  r.addEventListener('dblclick',()=>settle(toPos(conf()[3])));r.addEventListener('wheel',e=>{e.preventDefault();e.stopPropagation();cancelAnimationFrame(spin);spin=0;put(Math.min(lim(),Math.max(0,Math.round(pos)-Math.sign(e.deltaY))))},{passive:false});
  r.addEventListener('keydown',e=>{const n=e.shiftKey?10:1,d={ArrowUp:n,ArrowRight:n,ArrowDown:-n,ArrowLeft:-n,PageUp:10,PageDown:-10}[e.key],to=d?Math.round(pos)+d:e.key==='Home'?0:e.key==='End'?lim():e.key==='Backspace'||e.key==='Delete'?toPos(conf()[3]):null;if(to==null)return;e.preventDefault();e.stopPropagation();cancelAnimationFrame(spin);spin=0;put(Math.min(lim(),Math.max(0,to)))});
  const f=()=>{const[l,g,st,def,fmt]=conf(),[a,b]=g(),key=dial+a;if(built!==key){built=key;const n=Math.round(lim()),W=r.clientWidth||116;let s='';for(let i=0;i<=n;i++){const v=+(a+i*st).toFixed(2),maj=Math.abs(v/(st*10)-Math.round(v/(st*10)))<.001,y=-i*PITCH;s+=`<line class="${v===def?'def':maj?'maj':''}" x1="${W-12}" x2="${W-(maj||v===def?34:24)}" y1="${y}" y2="${y}"/>`+(maj?`<text x="${W-42}" y="${y}">${fmt(v)}</text>`:'')}tape.innerHTML=`<svg width="${W}" height="1">${s}</svg>`}
    if(!drag&&!spin){pos=toPos(S[dial]);paint()}now.textContent=fmt(S[dial]);r.setAttribute('aria-label',l);r.setAttribute('aria-valuemin',a);r.setAttribute('aria-valuemax',b);r.setAttribute('aria-valuenow',S[dial]);r.setAttribute('aria-valuetext',fmt(S[dial]))};
  const list=inSide(()=>radios('list','Value to adjust',keys,()=>dial,k=>{cancelAnimationFrame(spin);spin=0;dial=k;if(!calm())tape.animate([{opacity:0},{opacity:1}],{duration:180,easing:'ease'})},k=>{const b=h('b');sideSyncs.add(()=>b.textContent=DIALS[k][4](S[k]));return h('span',{},h('small',{},DIALS[k][0]),b)}));list.querySelectorAll('button').forEach((b,i)=>{b.className='item';b.id='d-'+keys[i]});
  const links=h('div',{class:'links',style:'display:grid;grid-auto-rows:50px;padding:0 0 10px 10px'},[['Camera','Lens'],['Quality','Quality'],['Image','Crop and rotate'],['Presets','Preset']].map(([t,l])=>{const b=h('b'),n=h('button',{class:'item',id:'l-'+t,'aria-haspopup':'true',onclick:()=>openDetail(t,n)},h('span',{},h('small',{},l),b));sideSyncs.add(()=>b.textContent=val(t));return n}));
  $('sideMain').append(h('div',{class:'ctl',style:'display:flex;flex-direction:column;min-height:0;overflow:auto'},list,links),r);sideSyncs.add(f);f()}

/* 2 Float: controls leave after a short rest, and any movement or key brings them back. */
let idleT;function wake(){win.classList.remove('idle');clearTimeout(idleT);if(variant===1&&live()&&!S.open)idleT=setTimeout(()=>{if(!win.querySelector(':focus-visible')&&!win.querySelector('.rail:hover,.dock:hover,.zooms:hover'))win.classList.add('idle')},2600)}
for(const t of['pointermove','pointerdown','keydown','focusin'])addEventListener(t,wake);

function setVariant(i){document.documentElement.dataset.instant='';closeDetail();cancelAnimationFrame(spin);spin=0;variant=i;win.dataset.v=i+1;const side=i>1;
  $('dock').append($('stats'),$('actions'));sideSyncs.clear();$('sideMain').replaceChildren();$('sideMain').inert=false;$('detail').classList.remove('on');$('side').hidden=!side;$('rail').hidden=$('panel').hidden=side;
  (side?$('detail'):$('panel')).append($('body'));win.style.setProperty('--sl',i===1?'50%':side?'288px':'76px');show(S.tab,true);if(i===2)tiles();if(i===3)dialView();
  for(const[n,on]of[['panel',!side],['side',side],['zooms',1],['timer',1],['toast',1],['rail',i===1],['dock',i===1]])glassOn($(n),!!on);for(const n of win.querySelectorAll('.title b,.wbtns'))glassOn(n,i===1);glassOn(win.querySelector('.status'));glassOn($('snap'),i===0||i===3);glassOn($('webcam'),i===0||i===3);
  if(i<2)S.open=i===0?innerWidth>=900:false;apply();video();requestAnimationFrame(()=>requestAnimationFrame(()=>{delete document.documentElement.dataset.instant}))}
const variants=[0,1,2,3].map(i=>()=>setVariant(i));
document.documentElement.dataset.instant='';setState(startState);
