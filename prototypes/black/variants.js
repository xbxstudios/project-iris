// Four black layouts on the shared state and controls in app.js. 0 Studio, 1 Focus, 2 Theater, 3 Deck.
const inSide=fn=>{const old=reg;reg=sideSyncs;const r=fn();reg=old;return r};
const L='<rect x="3" y="4" width="18" height="16" rx="3"/><path d="M9 4v16"/>',R='<rect x="3" y="4" width="18" height="16" rx="3"/><path d="M15 4v16"/>';$('tLeft').innerHTML=icon(L);$('tRight').innerHTML=icon(R);
$('tLeft').onclick=()=>{S.left=!S.left;apply()};$('tRight').onclick=()=>{S.right=!S.right;apply()};
function select(label,list,get,set){const n=h('select',{class:'sel','aria-label':label,onchange:()=>{set(n.value);after()}},list.map(x=>new Option(x,x))),f=()=>n.value=get();reg.add(f);f();return n}

/* Framing: drag the outline to choose what part of the picture is used, with zoom beside it. */
function framing(){const box=h('i'),pad=h('div',{class:'pad',role:'group',tabindex:0,'aria-label':'Position. Use the arrow keys to move the picture.',title:'Drag to position. Double-click to center.'},h('img',{src:'scene.svg',alt:''}),box),z=h('input',{type:'range',step:.1,'aria-label':'Zoom','aria-orientation':'vertical'}),o=h('span');
  const lim=v=>Math.max(-1,Math.min(1,v)),move=(x,y)=>{S.px=lim(x);S.py=lim(y);sync();video()};let d;
  pad.addEventListener('pointerdown',e=>{const k=scaleOf(),r=pad.getBoundingClientRect();d={x:e.clientX,y:e.clientY,px:S.px,py:S.py,w:r.width*(1-1/k)/2,h:r.height*(1-1/k)/2};pad.setPointerCapture(e.pointerId)});pad.addEventListener('pointermove',e=>{if(d&&d.w>1)move(d.px+(e.clientX-d.x)/d.w,d.py+(e.clientY-d.y)/d.h)});for(const t of['pointerup','pointercancel'])pad.addEventListener(t,()=>d=null);
  pad.addEventListener('dblclick',()=>{S.px=S.py=0;after()});pad.addEventListener('keydown',e=>{const m={ArrowLeft:[-1,0],ArrowRight:[1,0],ArrowUp:[0,-1],ArrowDown:[0,1]}[e.key],q=e.shiftKey?.5:.1;if(m){e.preventDefault();e.stopPropagation();move(S.px+m[0]*q,S.py+m[1]*q)}});
  z.addEventListener('input',()=>{S.zoom=+z.value;sync();video()});z.addEventListener('dblclick',()=>{S.zoom=1;after()});
  const f=()=>{const k=scaleOf(),[a,b]=LENS[S.lens];z.min=a;z.max=b;z.value=S.zoom;z.setAttribute('aria-valuetext',times(S.zoom));o.textContent=times(S.zoom);box.style.transform=`translate(${(1-1/k)*50*(1+S.px)}%,${(1-1/k)*50*(1+S.py)}%) scale(${1/k})`};reg.add(f);f();return h('div',{class:'framing'},pad,h('div',{class:'vz'},z,o))}
const act=(label,ic,fn,get)=>{const b=h('button',{class:'soft','aria-label':label,title:label,html:icon(ic),onclick:()=>{fn();after()}});if(get){const f=()=>b.setAttribute('aria-pressed',String(get()));reg.add(f);f()}return b};
const FOLDED=new Set(['Quality']);
function sec(t,...k){const id='f-'+t,b=h('button',{'aria-expanded':String(!FOLDED.has(t)),'aria-controls':id,onclick:()=>{const shut=!FOLDED.has(t);shut?FOLDED.add(t):FOLDED.delete(t);b.setAttribute('aria-expanded',String(!shut));fold.classList.toggle('shut',shut)},html:`<span>${t}</span>${icon('<path d="M6 9l6 6 6-6"/>')}`}),fold=h('div',{class:'fold'+(FOLDED.has(t)?' shut':''),id},h('div',{},...k));return h('section',{class:'sec'},b,fold)}
function studio(){$('side').append(h('div',{class:'scroll ctl'},...inSide(()=>[
  sec('Camera',G('Lens',select('Lens',Object.keys(LENS),()=>S.lens,setLens)),G('White balance',radios('seg','White balance',['Auto','Locked'],()=>S.wb,v=>S.wb=v)),toggle('Torch',()=>S.torch,v=>S.torch=v,()=>S.lens==='Front'?'The front camera has no torch':null),h('p',{class:'note'},"Exposure isn't available in Safari on this iPhone.")),
  sec('Framing',framing(),h('div',{class:'ico'},act('Mirror','<path d="M12 4v16M9 8l-5 8h5zM15 8l5 8h-5z"/>',()=>S.mirror=!S.mirror,()=>S.mirror),act('Rotate','<path d="M19 12a7 7 0 1 1-2.2-5.1L19 9M19 4v5h-5"/>',()=>S.turn+=90),act('Center','<circle cx="12" cy="12" r="3"/><path d="M12 3v3M12 18v3M3 12h3M18 12h3"/>',()=>{S.px=S.py=0;S.zoom=1})),radios('seg','Crop',Object.keys(CROPS),()=>S.crop,v=>S.crop=v)),
  sec('Adjustments',...Object.keys(IMG).map(k=>slider(k,IMG[k],()=>[-50,50],1,0,signed)),h('button',{class:'soft',id:'reset',onclick:()=>{applyPreset('None');after()}},'Reset')),
  sec('Quality',radios('seg','Mode',Object.keys(MODES),()=>S.mode,setMode),radios('seg','Resolution',RES,()=>S.res,setRes),radios('seg','Frame rate',['30','60'],()=>S.fps,v=>S.fps=v,x=>x+' fps',v=>v==='60'&&S.res!=='720p'?'Only at 720p on this iPhone':null),h('p',{class:'note'},'60 fps works only at 720p on this iPhone.'),VIEWS.Quality().at(-1))])))}
function saver(){const b=h('button',{class:'soft mini',id:'save',onclick:()=>{const name='Preset '+(Object.keys(PRESETS).length-3);PRESETS[name]=Object.fromEntries(Object.keys(ZERO).map(k=>[k,S[k]]));S.preset=name;presetsChanged();toast('Saved as '+name)}},'Save'),f=()=>b.disabled=S.preset!=='Custom';reg.add(f);f();return b}
function strip(){const n=$('strip');if(variant===0)inSide(()=>n.append(h('div',{class:'scroll'},h('div',{class:'striphead'},'Presets',saver()),looks())));if(variant===3)inSide(()=>n.append($('actions'),looks(),h('div',{style:'display:flex;gap:8px;align-items:center'},saver(),$('webcam'))))}
function tabs(){const list=TABS.slice(0,3);if(S.tab==='Presets')S.tab='Camera';$('side').append(inSide(()=>{const n=radios('seg','Controls',list,()=>S.tab,t=>{S.tab=t;show(t)},t=>h('span',{style:'display:flex;gap:6px;align-items:center',html:icon(I[t])+t}));n.classList.add('tabs','ctl');return n}),$('body'))}
function presetsChanged(){if(variant===1||variant===2)show('Presets',true);else setVariant(variant);sync()}

function chrome(){const on=live();win.classList.toggle('noleft',!S.left);win.classList.toggle('noright',!S.right);$('side').classList.toggle('shut',variant===0&&!S.left);$('strip').classList.toggle('shut',variant===0&&!S.right);$('tLeft').setAttribute('aria-pressed',String(S.left));$('tRight').setAttribute('aria-pressed',String(S.right));
  $('side').classList.toggle('off',!on);$('strip').classList.toggle('off',!on);$('body').classList.toggle('ctl',variant===3);$('side').inert=!on;win.querySelectorAll('#strip .looks,#strip .striphead').forEach(x=>x.inert=!on)}
let idleT;function wake(){win.classList.remove('idle');clearTimeout(idleT);if(variant===2&&live()&&!S.open)idleT=setTimeout(()=>{if(!win.querySelector(':focus-visible')&&!win.querySelector('.rail:hover,.dock:hover,.zooms:hover'))win.classList.add('idle')},2600)}
for(const t of['pointermove','pointerdown','keydown','focusin'])addEventListener(t,wake);

function setVariant(i){const fresh=i!==variant||!win.dataset.v;document.documentElement.dataset.instant='';variant=i;win.dataset.v=i+1;const rails=i===1||i===2;
  $('actions').append($('snap'),$('rec'),$('webcam'));$('dock').append($('stats'),$('actions'));$('panel').append($('body'));sideSyncs.clear();$('side').replaceChildren();$('strip').replaceChildren();
  $('rail').hidden=$('panel').hidden=!rails;$('side').hidden=rails;$('strip').hidden=rails;$('tLeft').hidden=$('tRight').hidden=i!==0;
  if(i===0){$('tools').append($('stats'),$('actions'));studio()}if(i===3){$('tools').append($('stats'));tabs()}strip();show(S.tab,true);
  for(const[n,on]of[['zooms',1],['timer',1],['toast',1],['rail',i===2],['dock',i===2],['panel',i===2]])glassOn($(n),!!on);for(const n of win.querySelectorAll('.title>b,.wbtns,.status'))glassOn(n,i===2);
  if(fresh){if(rails)S.open=i===1&&innerWidth>=900;S.left=true;S.right=innerWidth>=1000}apply();video();requestAnimationFrame(()=>requestAnimationFrame(()=>delete document.documentElement.dataset.instant))}
const variants=[0,1,2,3].map(i=>()=>setVariant(i));
document.documentElement.dataset.instant='';setState(startState);
