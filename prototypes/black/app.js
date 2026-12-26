// Throwaway prototype. Phone limits match what was measured on the test iPhone; everything else is simulated.
const $=id=>document.getElementById(id),win=$('win');
const h=(t,p={},...k)=>{const n=document.createElement(t);for(const[a,v]of Object.entries(p)){if(a.startsWith('on'))n.addEventListener(a.slice(2),v);else if(a==='html')n.innerHTML=v;else if(typeof v==='boolean')n.toggleAttribute(a,v);else if(v!=null)n.setAttribute(a,v)}n.append(...k.flat().filter(x=>x!=null&&x!==false));return n};
const icon=d=>`<svg class="i" viewBox="0 0 24 24" aria-hidden="true">${d}</svg>`;
const I={Camera:'<rect x="3" y="7" width="18" height="13" rx="4"/><circle cx="12" cy="13.5" r="3.5"/><path d="M9 7l1.2-2.2h3.6L15 7"/>',Quality:'<path d="M4 18a8.5 8.5 0 1 1 16 0"/><path d="M12 15l4-5"/>',Image:'<path d="M4 7h9M19 7h1M4 17h1M11 17h9"/><circle cx="16" cy="7" r="2.6"/><circle cx="8" cy="17" r="2.6"/>',Presets:'<rect x="4" y="4" width="7" height="7" rx="2"/><rect x="13" y="4" width="7" height="7" rx="2"/><rect x="4" y="13" width="7" height="7" rx="2"/><rect x="13" y="13" width="7" height="7" rx="2"/>',snap:'<path d="M4 9V7a3 3 0 0 1 3-3h2M15 4h2a3 3 0 0 1 3 3v2M20 15v2a3 3 0 0 1-3 3h-2M9 20H7a3 3 0 0 1-3-3v-2"/><circle cx="12" cy="12" r="3"/>',webcam:'<rect x="3" y="6" width="12" height="12" rx="3.5"/><path d="M15 11l6-3.5v9L15 13"/>'};
const TABS=['Camera','Quality','Image','Presets'],ZERO={bright:0,contrast:0,sat:0,temp:0},IMG={bright:'Brightness',contrast:'Contrast',sat:'Saturation',temp:'Temperature'};
const PRESETS={None:ZERO,Desk:{bright:6,contrast:8,sat:-4,temp:10},Evening:{bright:14,contrast:4,sat:-8,temp:-18},Punchy:{bright:2,contrast:22,sat:18,temp:0}};
const LENS={Auto:[.5,10],'Ultra wide':[1,10],Wide:[1,10],Telephoto:[1,10],Front:[1,10]},QUICK=[.5,1,2,3,5];
const MODES={Call:['Lowest delay, for video calls','1080p'],Studio:['Best picture, for recording','4K'],Remote:['Adapts to slow connections','720p']},RES=['720p','1080p','4K'],CROPS={Full:0,'4:3':12.5,'1:1':21.875,'9:16':34.18};
const S={state:'live',open:true,tab:'Camera',lens:'Auto',zoom:1,wb:'Auto',torch:false,mode:'Call',res:'1080p',fps:'30',crop:'Full',mirror:false,turn:0,preset:'None',webcam:true,rec:0,px:0,py:0,left:true,right:true,...ZERO};
const NAMES={live:'Live',weak:'Weak connection',reconnecting:'Reconnecting',background:'Phone in background',denied:'Permission denied',first:'First run',waiting:'Waiting for a phone',approval:'Approval',connecting:'Connecting',error:'Error'};
const STATUS={live:['ok','iPhone connected'],weak:['warn','Weak connection'],reconnecting:['warn','Reconnecting'],background:['warn','Camera paused'],denied:['bad','No camera access'],first:['','Not set up'],waiting:['','No phone connected'],approval:['warn','New phone'],connecting:['','Connecting'],error:['bad','Not running']};
const live=()=>S.state==='live'||S.state==='weak',held=()=>S.state==='reconnecting'||S.state==='background';
const calm=()=>'instant'in document.documentElement.dataset||matchMedia('(prefers-reduced-motion:reduce)').matches;
addEventListener('keydown',()=>document.documentElement.dataset.instant='',true);for(const t of['pointerdown','pointermove'])addEventListener(t,()=>delete document.documentElement.dataset.instant,true);
const times=v=>(+v).toFixed(1)+'×',signed=v=>(v>0?'+':'')+v;

/* Video geometry. Layout jumps to the end; the picture glides there with a transform, from wherever it is right now. */
let glide;
function layout(animate){const f=$('frame'),st=$('stage'),old=f.getBoundingClientRect();glide?.cancel();
  const w=Math.min(st.clientWidth,st.clientHeight*16/9),ht=w*9/16;Object.assign(f.style,{width:w+'px',height:ht+'px',left:(st.clientWidth-w)/2+'px',top:(st.clientHeight-ht)/2+'px'});st.style.setProperty('--fx',(st.clientWidth-w)/2+'px');st.style.setProperty('--fy',(st.clientHeight-ht)/2+'px');
  if(animate&&!calm()&&old.width){const n=f.getBoundingClientRect();if(Math.abs(n.width-old.width)+Math.abs(n.left-old.left)>1)glide=f.animate([{transform:`translate(${old.left-n.left}px,${old.top-n.top}px) scale(${old.width/n.width})`},{transform:'none'}],{duration:520,easing:getComputedStyle(document.documentElement).getPropertyValue('--smooth')})}}
function filt(v){return`brightness(${1+v.bright/100}) contrast(${1+v.contrast/100}) saturate(${1+v.sat/50})`}
const tone=v=>v.temp>0?`rgba(255,140,30,${v.temp/70})`:`rgba(40,120,255,${-v.temp/70})`;
const scaleOf=()=>1+(S.zoom-.5)*.55;
function video(smooth){const c=$('cam');c.classList.toggle('glide',!!smooth);const side=S.turn%180?16/9:1;const k=scaleOf();c.style.transform=`translate(${-S.px*(k-1)*50}%,${-S.py*(k-1)*50}%) rotate(${S.turn}deg) scale(${(S.mirror?-1:1)*side*k},${side*k})`;c.style.filter=filt(S);$('tint').style.background=tone(S);$('frame').style.setProperty('--cx',CROPS[S.crop]+'%');
  const z=$('zooms'),i=QUICK.indexOf(S.zoom);if(i>=0)z.style.setProperty('--i',i);z.style.setProperty('--o',i<0?0:1);[...z.children].forEach((b,j)=>{b.setAttribute('aria-checked',String(i===j));b.disabled=QUICK[j]<LENS[S.lens][0];b.style.opacity=b.disabled?.35:1})}

/* Controls keep their DOM node so their own transitions can run and be interrupted. */
const syncs=new Set(),sideSyncs=new Set();let reg=syncs;const sync=()=>{syncs.forEach(f=>f());sideSyncs.forEach(f=>f())};
function radios(cls,label,list,get,set,render=x=>x,why=()=>null){const w=h('div',{class:cls,role:'radiogroup','aria-label':label,style:`--n:${list.length}`}),bs=list.map(v=>h('button',{role:'radio',class:cls==='wrap'?'soft':null,onclick:()=>{set(v);after()}},render(v)));
  w.append(...bs);w.addEventListener('keydown',e=>{const d={ArrowRight:1,ArrowDown:1,ArrowLeft:-1,ArrowUp:-1}[e.key];if(!d)return;e.preventDefault();e.stopPropagation();const ok=bs.filter(b=>!b.disabled),n=ok[(ok.indexOf(document.activeElement)+d+ok.length)%ok.length];n.click();n.focus()});
  const f=()=>{const i=list.indexOf(get());w.style.setProperty('--i',Math.max(0,i));bs.forEach((b,j)=>{b.setAttribute('aria-checked',String(i===j));b.tabIndex=i===j||(i<0&&!j)?0:-1;b.disabled=!!why(list[j]);b.title=why(list[j])||''})};reg.add(f);f();return w}
function slider(key,label,range,step,def,fmt){const r=h('input',{type:'range',step,'aria-label':label,id:'s-'+key}),o=h('output'),w=h('div',{class:'sl',title:'Double-click to reset'},h('div',{class:'fill'}),r,h('span',{},label),o);
  const f=()=>{const[a,b]=range();r.min=a;r.max=b;r.value=S[key];const p=(S[key]-a)/(b-a);w.classList.toggle('mid',a<0);w.style.setProperty('--p',p);w.style.setProperty('--f',a<0?2*p-1:p);o.textContent=fmt(S[key]);r.setAttribute('aria-valuetext',fmt(S[key]))};
  const set=v=>{const[a,b]=range();S[key]=+Math.min(b,Math.max(a,v)).toFixed(2);if(key in ZERO)S.preset='Custom';sync();video()};
  r.addEventListener('input',()=>set(+r.value));r.addEventListener('dblclick',()=>set(def));r.addEventListener('keydown',e=>{const d={ArrowUp:1,ArrowRight:1,ArrowDown:-1,ArrowLeft:-1}[e.key];if(d&&e.shiftKey){e.preventDefault();set(S[key]+d*step*10)}else if(e.key==='Backspace'||e.key==='Delete')set(def)});reg.add(f);f();return w}
function toggle(label,get,set,off=()=>null){const b=h('button',{class:'sw',role:'switch',onclick:()=>{set(!get());after()}},h('span',{},label),h('i')),f=()=>{b.setAttribute('aria-checked',String(get()));b.disabled=!!off();b.title=off()||''};reg.add(f);f();return b}
const live1=(tag,cls,fn)=>{const n=h(tag,{class:cls}),f=()=>fn(n);reg.add(f);f();return n};
function after(){sync();video(true);stats()}
const actual=()=>S.state==='weak'?{res:'720p',fps:'24',rate:'1.3 Mb/s',ms:'310 ms'}:{res:S.res,fps:S.fps,rate:S.mode==='Remote'?'2.1 Mb/s':'4.2 Mb/s',ms:S.mode==='Studio'?'190 ms':'128 ms'};
const G=(t,...k)=>h('div',{class:'group'},t?h('h3',{},t):null,...k);
const setLens=l=>{S.lens=l;S.zoom=Math.max(LENS[l][0],S.zoom);if(l==='Front')S.torch=false},setMode=m=>{S.mode=m;S.res=MODES[m][1];S.fps='30'},setRes=r=>{S.res=r;if(r!=='720p')S.fps='30'};
const applyPreset=p=>Object.assign(S,{preset:p},PRESETS[p]);
const looks=()=>radios('looks','Presets',Object.keys(PRESETS),()=>S.preset,applyPreset,p=>h('span',{class:'look',style:'display:grid'},h('div',{},h('img',{src:'scene.svg',alt:'',draggable:'false',style:'filter:'+filt(PRESETS[p])}),h('u',{style:'background:'+tone(PRESETS[p])}),h('kbd',{},'Alt '+(Object.keys(PRESETS).indexOf(p)+1))),p));
const VIEWS={
Camera:()=>[h('h2',{},'Camera'),G('Lens',radios('wrap','Lens',Object.keys(LENS),()=>S.lens,setLens)),slider('zoom','Zoom',()=>LENS[S.lens],.1,1,times),G('White balance',radios('seg','White balance',['Auto','Locked'],()=>S.wb,v=>S.wb=v)),toggle('Torch',()=>S.torch,v=>S.torch=v,()=>S.lens==='Front'?'The front camera has no torch':null),h('p',{class:'note'},"Exposure isn't available in Safari on this iPhone.")],
Quality:()=>[h('h2',{},'Quality'),radios('modes','Mode',Object.keys(MODES),()=>S.mode,setMode,m=>h('span',{style:'display:grid'},m,h('small',{},MODES[m][0]))),G('Resolution',radios('seg','Resolution',RES,()=>S.res,setRes)),G('Frame rate',radios('seg','Frame rate',['30','60'],()=>S.fps,v=>S.fps=v,x=>x,v=>v==='60'&&S.res!=='720p'?'Only at 720p on this iPhone':null),h('p',{class:'note'},'60 fps works only at 720p on this iPhone.')),
 live1('div','kv',n=>{const a=actual(),l=S.state==='weak'?' class="low"':'';n.innerHTML=`<span></span><span>Asked</span><span>Actual</span><span>Resolution</span><b>${S.res}</b><b${l}>${a.res}</b><span>Frame rate</span><b>${S.fps}</b><b${l}>${a.fps}</b><span>Bitrate</span><b>Auto</b><b${l}>${a.rate}</b><span>Delay</span><b></b><b${l}>${a.ms}</b>`})],
Image:()=>[h('h2',{},'Image',h('button',{class:'soft mini',id:'reset',onclick:()=>{applyPreset('None');S.crop='Full';S.mirror=false;S.turn=Math.round(S.turn/360)*360;S.px=S.py=0;after()}},'Reset')),h('div',{class:'group'},Object.keys(IMG).map(k=>slider(k,IMG[k],()=>[-50,50],1,0,signed))),G('Crop',radios('seg','Crop',Object.keys(CROPS),()=>S.crop,v=>S.crop=v)),h('div',{class:'two'},live1('button','soft',n=>{n.textContent='Mirror';n.setAttribute('aria-pressed',String(S.mirror));n.onclick=()=>{S.mirror=!S.mirror;after()}}),h('button',{class:'soft',onclick:()=>{S.turn+=90;after()}},'Rotate'))],
Presets:()=>[h('h2',{},'Presets',live1('button','soft mini',n=>{n.textContent='Save current';n.id='save';n.disabled=S.preset!=='Custom';n.onclick=()=>{const name='Preset '+(Object.keys(PRESETS).length-3);PRESETS[name]=Object.fromEntries(Object.keys(ZERO).map(k=>[k,S[k]]));S.preset=name;presetsChanged();toast('Saved as '+name)}})),looks()]};
let shown;
function show(tab,force){if(shown===tab&&!force)return;const dir=TABS.indexOf(tab)>=TABS.indexOf(shown)?1:-1,first=!shown;shown=tab;syncs.clear();const b=$('body');b.replaceChildren(...VIEWS[tab]());b.scrollTop=0;
  if(!first&&!force&&!calm()&&win.classList.contains('open'))b.animate([{opacity:0,transform:`translateY(${dir*14}px)`},{opacity:1,transform:'none'}],{duration:220,easing:'cubic-bezier(.23,1,.32,1)'})}
function rail(){const on=S.open&&live();$('rail').style.setProperty('--i',TABS.indexOf(S.tab));$('rail').classList.toggle('off',!live());[...$('rail').querySelectorAll('button')].forEach(b=>{b.setAttribute('aria-expanded',String(on&&b.dataset.t===S.tab));b.disabled=!live()})}
function panel(tab){if(S.open&&S.tab===tab)S.open=false;else{S.tab=tab;show(tab);S.open=true}$('panel').style.setProperty('--oy',12+TABS.indexOf(tab)*25+'%');apply()}

/* App states */
const btn=(t,o,main)=>h('button',{class:'soft'+(main?' main':''),onclick:o},t),go=s=>()=>setState(s);
const ask=(t,p,...b)=>h('div',{},h('h2',{},t),...[].concat(p).map(x=>typeof x==='string'?h('p',{},x):x),b.length?h('div',{class:'btns'},b):null);
const MSG={first:()=>ask('How will your iPhone connect?',['Both options are secure. You can set up the other one later.',h('div',{class:'picks'},h('button',{class:'soft pick',onclick:go('waiting')},'Tailscale',h('small',{},'Works at home and away, with no certificate to install. Your PC name will appear in public certificate logs.')),h('button',{class:'soft pick',onclick:go('waiting')},'Home network only',h('small',{},'Works without an account. You install and trust a certificate on the iPhone once.')))]),
waiting:()=>h('div',{class:'pair'},h('div',{class:'qr',role:'img','aria-label':'Pairing QR code',html:window.QR}),h('div',{},h('h2',{},'Scan with your iPhone'),h('p',{},'Point the Camera app at the code. It works once.'),h('div',{class:'url'},h('code',{},'https://my-pc.example/pair/7K2M'),btn('Copy',()=>toast('Address copied'))),h('p',{class:'note'},'Approved phones connect on their own when you open Iris in Safari.'))),
approval:()=>ask('Allow this iPhone?',['Check that the phone shows the same number.',h('div',{class:'digits'},[...'4821'].map(d=>h('b',{},d))),'You only do this once.'],btn('Allow',pair,1),btn('Reject',go('waiting'))),
connecting:()=>h('div',{style:'justify-items:center;text-align:center'},h('div',{class:'spin'}),h('h2',{},'Connecting to iPhone'),h('div',{class:'btns'},btn('Cancel',go('waiting')))),
reconnecting:()=>ask('Connection lost. Reconnecting…',S.rec?'Your recording so far is safe. Your webcam shows a placeholder.':'Your webcam shows a placeholder until the picture is back.',btn('Pair again',go('waiting'))),
background:()=>ask('Open Iris on your iPhone','iOS stops the camera when Safari is in the background or the phone is locked. The picture returns when you open Safari again.'),
denied:()=>ask('Safari blocked the camera','On the iPhone, open the page menu in the address bar, choose Website Settings, and set Camera to Allow. Then reload the page.',btn('Show the QR code',go('waiting'),1)),
error:()=>ask("Iris can't start its phone connection",'Another program is using port 8443. Close it and try again.',btn('Try again',go('waiting'),1))};
let pairT;function pair(){setState('connecting');pairT=setTimeout(()=>setState('live'),1400)}
function setState(s){clearTimeout(pairT);S.state=s;$('state').value=s;const u=new URL(location);u.searchParams.set('s',s);history.replaceState(null,'',u);
  for(const m of $('msgs').children){m.classList.add('out');m.inert=true;setTimeout(()=>m.remove(),calm()?0:160)}if(MSG[s])$('msgs').append(h('div',{class:'msg',role:'status'},MSG[s]()));
  toast(s==='weak'?'Quality lowered to keep the picture moving':'',s==='weak');apply()}
let variant=0;function apply(){const[c,t]=STATUS[S.state];win.querySelector('.status .dot').className='dot '+c;$('status').textContent=t;win.classList.toggle('open',S.open&&live());win.classList.toggle('live',live());win.classList.toggle('held',held());win.classList.toggle('nofeed',!live()&&!held());rail();layout(true);sync();stats();
  wake();chrome();$('snap').disabled=!live();$('rec').disabled=!live()&&!S.rec;$('rec').setAttribute('aria-pressed',String(!!S.rec));$('rec').setAttribute('aria-label',S.rec?'Stop recording':'Record');$('recText').textContent=S.rec?'Stop':'Record';$('timer').classList.toggle('on',!!S.rec);$('webcam').setAttribute('aria-checked',String(S.webcam));$('webcam').innerHTML=icon(I.webcam)+(S.webcam?'Webcam on':'Webcam off')}
function stats(){const a=actual(),n=$('stats');if(live())n.textContent=`${a.res} · ${a.fps} fps · ${a.rate} · ${a.ms}`;n.style.opacity=live()?1:0}
let toastT;function toast(t,stay){clearTimeout(toastT);const n=$('toast');if(t)n.textContent=t;n.classList.toggle('on',!!t);if(t&&!stay)toastT=setTimeout(()=>n.classList.remove('on'),2200)}
let recT;function record(){if(S.rec){clearInterval(recT);S.rec=0;toast('Recording saved to Videos\\Iris')}else if(live()){S.rec=1;$('clock').textContent='0:00';recT=setInterval(()=>{S.rec++;const s=S.rec-1;$('clock').textContent=Math.floor(s/60)+':'+String(s%60).padStart(2,'0')},1000)}apply()}
function snapshot(){if(!live())return;toast('Snapshot saved to Pictures\\Iris');if(calm())return;const f=$('frame'),c=f.cloneNode(true),st=$('stage');win.querySelectorAll('.shot').forEach(x=>x.remove());c.removeAttribute('id');c.querySelectorAll('[id]').forEach(x=>x.removeAttribute('id'));c.classList.add('shot');st.append(c);
  // The still shrinks into the corner to show it was taken, rests, then leaves the way it was heading.
  const s=132/f.offsetWidth,to=`translate(14px,${f.offsetHeight*(1-s)-14}px) scale(${s})`,clip=r=>`inset(0 ${CROPS[S.crop]}% round ${r}px)`;c.animate([{transform:'none',clipPath:clip(20)},{transform:to,clipPath:clip(12/s)}],{duration:420,easing:'cubic-bezier(.32,.72,0,1)',fill:'forwards'});c.animate([{opacity:1},{opacity:0}],{delay:1700,duration:200,easing:'ease',fill:'forwards'}).onfinish=()=>c.remove()}

TABS.forEach(t=>$('rail').append(h('button',{'data-t':t,id:'r-'+t,'aria-controls':'panel',onclick:()=>panel(t),html:icon(I[t])+`<span>${t}</span>`})));
QUICK.forEach(z=>$('zooms').append(h('button',{role:'radio',id:'z'+z*10,'aria-label':z+' times zoom',onclick:()=>{S.zoom=z;after()}},z===.5?'.5':z+'×')));
$('snap').innerHTML=icon(I.snap)+'Snapshot';$('snap').onclick=snapshot;$('rec').onclick=record;$('webcam').onclick=()=>{S.webcam=!S.webcam;apply()};
$('stage').addEventListener('wheel',e=>{if(!live())return;const[a,b]=LENS[S.lens];S.zoom=+Math.min(b,Math.max(a,S.zoom-Math.sign(e.deltaY)*.1)).toFixed(1);sync();video()},{passive:true});
addEventListener('keydown',e=>{if(e.key==='F9'){e.preventDefault();record()}else if(e.key==='F10'){e.preventDefault();snapshot()}else if(e.key==='F8'){e.preventDefault();$('webcam').click()}else if(e.altKey&&/^[1-9]$/.test(e.key)&&live()){const p=Object.keys(PRESETS)[e.key-1];if(p){e.preventDefault();applyPreset(p);after()}}else if(e.key==='Escape'&&S.open&&live()&&(variant===1||variant===2)){S.open=false;apply();$('r-'+S.tab).focus()}});
new ResizeObserver(()=>{if(!glide||glide.playState!=='running')layout()}).observe($('stage'));
$('state').append(...Object.entries(NAMES).map(([v,t])=>new Option(t,v)));$('state').onchange=e=>setState(e.target.value);
$('next').onclick=()=>{const o=['waiting','approval'];const i=o.indexOf(S.state);if(i===1)pair();else setState(o[i+1])};
const q=new URLSearchParams(location.search);if(TABS.includes(q.get('t')))S.tab=q.get('t');if(innerWidth<900)S.open=false;
const startState=NAMES[q.get('s')]?q.get('s'):'live';
