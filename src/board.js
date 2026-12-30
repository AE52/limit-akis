// ---- Şema. Kutular adımların kendisidir: listede ne varsa burada odur, çalışma biçimi değişmez.
// Bağlı olmayan zincirler cur.loose içinde durur ve çalışmaz.
const NW=210,GX=270,TOP=28,$b=$("bview"),layer=$("blayer"),wires=$("bwires");
let sel=null,held=false,cam={x:40,y:60,k:1},where=new Map(),shape_="";
const TRIG={enabled:["Limit dolunca","Claude Code limiti bitince başlar"],onReset:["Limit yenilenince","Limit geri gelince başlar"],dailyAt:["Saatinde","Her gün seçtiğin saatte"],everyMin:["Aralıkla","Belirli dakikada bir"],event:["Olayla","Başka bir program haber verince"]};
ICON.trig="M13 3L5 14h6l-1 7 8-11h-6z";ICON.start="M4 5h16v14H4zM4 9h16";ICON.waitImage="M4 5h16v14H4zM4 16l5-5 4 4 3-3 4 4";
const loose=()=>cur.loose||[],chains=()=>[cur.steps,...loose()],isBox=s=>typeof s==="object";
/// Her adımın yeri: içinde olduğu liste, sırası, üst adımları, ana akışta mı.
function spots(){const m=new Map(),go=(list,parents,free)=>list.forEach((s,i)=>{m.set(s,{s,list,i,parents,free});for(const k of["steps","otherwise"])if(s[k])go(s[k],[...parents,s],free)});go(cur.steps,[],false);loose().forEach(l=>go(l,[],true));return m}
/// Kutunun sağındaki çıkışlar.
const outs=(s,p)=>[...s.type==="if"?[["steps","ise"],["otherwise","değilse"]]:s.steps?[["steps",s.type==="retry"?"denenecek":"her tur"]]:[],...["break","continue"].includes(s.type)&&!p.list[p.i+1]?[]:[["next",s.steps?"sonra":""]]];
const PICS=["click","type","select","save","waitImage"],framed=s=>PICS.includes(s.type)&&(s.image!=null||s.shot),tall=s=>56+(framed(s)?74:0)+(s.steps?outs(s,{list:[],i:0}).length*24+4:0);
const portY=(s,k,p)=>s.steps?tall(s)-outs(s,p).length*24+outs(s,p).findIndex(o=>o[0]===k)*24+6:TOP;
const pos=s=>where.get(s);
/// Soldan sağa dizer; döngü ve koşulların içi bir alt sıraya iner. Dönen: kapladığı alt ve sağ sınır.
function arrange(list,x,y){let low=y,right=x;for(const s of list){where.set(s,[x,y]);let next=x+GX,down=y+tall(s)+46;for(const k of["steps","otherwise"])if(s[k]?.length){const r=arrange(s[k],x+GX,down);next=Math.max(next,r.right);down=r.low+46}low=Math.max(low,y+tall(s),down-46);x=next;right=x}return{low,right}}
function lay(){where=new Map();const all=[...spots().values()];if(!all.some(p=>p.s.at)){let y=60;for(const l of chains()){y=arrange(l,GX*2,y).low+90}return}
 // Yerleştirilmiş şemaya listeden eklenen kutu, öncekinin sağına ya da içine girdiği kutunun altına gelir.
 for(const{s,list,i,parents}of all){let at=s.at;if(!at){const b=list[i-1],up=parents.at(-1),o=b?pos(b):up?pos(up):[GX,60];at=[o[0]+GX,o[1]+(b||!up?0:tall(up)+46)];while([...where].some(([o,p])=>Math.abs(p[0]-at[0])<NW&&at[1]<p[1]+tall(o)+10&&p[1]<at[1]+tall(s)+10))at=[at[0],at[1]+40]}where.set(s,at)}}
/// İlk elle taşımada herkes bulunduğu yere sabitlenir.
const freeze=()=>{for(const[s,p]of where)if(isBox(s))s.at=p.map(Math.round)};
const triggers=()=>Object.keys(TRIG).filter(k=>cur[k]);
const trigSay=k=>k==="dailyAt"?plan({dailyAt:cur.dailyAt,days:cur.days}).join():k==="everyMin"?plan({everyMin:cur.everyMin,days:cur.days,hours:cur.hours}).join():k==="event"?`“${cur.event}”`:T(cur.confirm?"önce sorar":"sormadan başlar");
const curve=(a,b)=>{const d=Math.max(50,Math.abs(b[0]-a[0])/2);return`M${a}C${a[0]+d} ${a[1]} ${b[0]-d} ${b[1]} ${b}`};
const svg=(t,p={})=>{const e=document.createElementNS("http://www.w3.org/2000/svg",t);for(const k in p)e.setAttribute(k,p[k]);return e};
const pic=s=>s.image?"data:image/png;base64,"+s.image:"";
const camera=()=>{layer.style.transform=`translate(${cam.x}px,${cam.y}px) scale(${cam.k})`;$b.style.backgroundPosition=`${cam.x}px ${cam.y}px`;$b.style.backgroundSize=`${22*cam.k}px ${22*cam.k}px`;$("bzoom").textContent=Math.round(cam.k*100)+"%"};
function drawBoard(){if($("board").hidden||!cur)return;if(!held)lay();const P=spots(),first=cur.steps[0],o=first?pos(first):[GX*2,60],trig=triggers();
 if(isBox(sel)&&sel&&!P.has(sel))sel=null;if(typeof sel==="string"&&sel!=="start"&&!cur[sel])sel=null;
 where.set("start",[o[0]-GX,o[1]]);(trig.length?trig:["hand"]).forEach((k,n,l)=>where.set(k,[o[0]-GX*2,o[1]+(n-(l.length-1)/2)*76]));
 layer.querySelectorAll(".nd,.wb").forEach(e=>e.remove());wires.replaceChildren();
 const box=(key,cls,ico,name,sub)=>{const d=el("div",null,{className:"nd "+cls+(sel===key?" sel":""),tabIndex:0,role:"button"}),[x,y]=pos(key),h=el("div",null,{className:"hh"}),ic=el("span",null,{className:"ic"}),tx=el("span",null,{className:"tx"});d.style.left=x+"px";d.style.top=y+"px";d.key=key;ic.append(icon(ico));tx.append(el("b",name),el("small",sub,{title:sub}));h.append(ic,tx);d.append(h);d.setAttribute("aria-label",name+(sub?": "+sub:""));layer.append(d);return d};
 const out=(d,from,port,y,label)=>{const b=el("button",null,{className:"pt out",ariaLabel:T("Buradan bağla ya da adım ekle"),title:T("Sürükle: bağla. Tıkla: adım ekle.")});b.style.top=y-8+"px";b.wire={from,port};d.append(b);if(label){const l=el("span",T(label),{className:"pl"});l.style.top=y-8+"px";d.append(l)}};
 const inn=d=>d.append(el("i",null,{className:"pt in"}));
 for(const k of trig)box(k,"trig","trig",T(TRIG[k][0]),trigSay(k));if(!trig.length)box("hand","trig","trig",T("Elle başlar"),T("Tetikleyici eklemek için tıkla"));
 const st=box("start","start","start",T("Sayfayı aç"),cur.url||T("adres yok"));inn(st);out(st,"start","next",TOP);
 for(const{s,list,i,parents,free}of P.values()){const d=box(s,tone(s.type)+(free?" free":"")+(s.off?" off":""),s.type,T(KIND[s.type][0]),SAY[s.type]?.(s)||"");inn(d);d.style.minHeight=tall(s)+"px";
  if(framed(s)){if(s.image)d.append(el("img",null,{className:"pic",src:pic(s),alt:"",draggable:false}));else d.append(el("span",T("Yeri işaretle"),{className:"pic none"}))}
  const lost=!free&&!near(parents)&&(s.item||s.cond?.item),tag=lost?"döngü dışında":free?"bağlı değil":undone(s)?"doldurulacak":lacks(s)?"eksik":s.off?"kapalı":"";if(tag)d.firstChild.append(el("span",T(tag),{className:"tag"+(free||s.off?"":" bad")}));
  for(const[k,l]of outs(s,{list,i}))out(d,s,k,portY(s,k,{list,i}),l)}
 const wire=(a,b,from,port)=>{const g=svg("g"),p=curve(a,b);g.append(svg("path",{d:p}));wires.append(g);if(!from)return;const hit=svg("path",{d:p,class:"hit"}),w=el("div",null,{className:"wb"});g.append(hit);w.style.left=(a[0]+b[0])/2+"px";w.style.top=(a[1]+b[1])/2+"px";hit.onpointerenter=()=>w.classList.add("on");hit.onpointerleave=()=>setTimeout(()=>w.classList.remove("on"),700);
  const plus=btn("+",T("Araya adım ekle"),e=>openMenu(e,{from,port})),cut=btn("✕",T("Bağlantıyı kopar"),()=>edit(()=>cutAt(from,port)));w.append(plus,cut);layer.append(w)};
 const L=s=>[pos(s)[0],pos(s)[1]+TOP],R=(s,k="next")=>[pos(s)[0]+NW,pos(s)[1]+(isBox(s)?portY(s,k,P.get(s)):TOP)];
 for(const k of trig.length?trig:["hand"])wire(R(k),L("start"));if(first)wire(R("start"),L(first),"start","next");
 for(const{s,list,i}of P.values()){if(list[i+1])wire(R(s),L(list[i+1]),s,"next");for(const k of["steps","otherwise"])if(s[k]?.[0])wire(R(s,k),L(s[k][0]),s,k)}
 camera();paintBoard();if(!held)drawSide()}
/// Çalışan ve duran adım, listedekiyle aynı biçimde işaretlenir.
function paintBoard(){if($("board").hidden||!cur)return;const live=S.running?.flow===cur.id?stepAt(S.running.step):null,bad=!live&&S.stopped?.[cur.id]?stepAt(S.stopped[cur.id]):null;layer.querySelectorAll(".nd").forEach(d=>{d.classList.toggle("live",!!live&&d.key===live);d.classList.toggle("bad",!!bad&&d.key===bad)})}
// ---- Değiştirme
/// from'un port çıkışından sonra gelenler: hangi liste, kaçıncı sıradan.
const after=(from,port)=>{if(from==="start")return{list:cur.steps,i:0,parents:[]};const p=spots().get(from);return port==="next"?{list:p.list,i:p.i+1,parents:p.parents}:{list:from[port],i:0,parents:[...p.parents,from]}};
const stash=l=>{if(l.length)(cur.loose||=[]).push(l)},tidy=()=>{if(cur.loose){cur.loose=cur.loose.filter(l=>l.length);if(!cur.loose.length)delete cur.loose}};
const inside=(l,s)=>l.some(x=>x===s||["steps","otherwise"].some(k=>x[k]&&inside(x[k],s)));
function cutAt(from,port){const{list,i}=after(from,port);stash(list.splice(i))}
function join(from,port,to){const p=spots().get(to),tail=p.list.slice(p.i),a=after(from,port);if(a.list[a.i]===to)return;
 if(from===to||isBox(from)&&inside(tail,from))no("Bu bağlantı kendine döner. Tekrarlatmak için bir döngü kutusu ekle ve adımları onun “her tur” çıkışına bağla.");
 const running=from==="start"||!spots().get(from).free;if(running&&tail.some(tied)&&!near(a.parents))no("Bu adım bir döngünün öğesine bağlı; o döngünün dışına taşınamaz.");
 p.list.splice(p.i);const b=after(from,port);stash(b.list.splice(b.i));b.list.push(...tail)}
/// Her değişiklik aynı yoldan: çiz, kaydet; hata olursa mesaj.
const edit=(f,next)=>go(async()=>{freezeIf();const m=f();tidy();if(next!==undefined)sel=next;dest={list:dest.list,parents:home(dest.list)};if(!dest.parents)rooted();drawSteps();await save();return m||""},"")();
/// Elle dizilmiş şemada kutular bir değişiklikten sonra da yerinde kalır.
const freezeIf=()=>{if([...spots().keys()].some(s=>s.at))freeze()};
const blank=k=>{const d=KIND[k][2]||{label:"",item:false,...k==="type"?{value:"",clear:true,submit:false}:k==="save"?{name:""}:k==="select"?{value:""}:{}},s={type:k,...structuredClone({...d,cond:null})};if(d.cond)s.cond=cond();else delete s.cond;return s};
/// Yeni kutu: çıkışa bağlı, araya ya da boşa.
function insert(s,link,at){if(link){const{list,i}=after(link.from,link.port);if(at){freeze();s.at=at}list.splice(i,0,s)}else{if(at){freeze();s.at=at}if(!cur.steps.length)cur.steps.push(s);else stash([s])}return""}
function drop(s){const p=spots().get(s);p.list.splice(p.i,1);for(const k of["steps","otherwise"])if(s[k])stash(s[k].splice(0));return T("Adım silindi.")}
// ---- Yandaki ayarlar
function drawSide(){const b=$("bside");const now=b.contains(document.activeElement)?document.activeElement:null;if(now?.matches("input:not([type=checkbox]),textarea")&&b.key===sel&&sel)return;const back=b.key===sel&&now?.dataset.f;if(back)queueMicrotask(()=>[...b.querySelectorAll("[data-f]")].find(e=>e.dataset.f===back)?.focus({preventScroll:true}));b.key=sel;b.replaceChildren();const h=(t,x)=>{b.append(el("h3",T(t)));if(x)b.append(el("p",T(x),{className:"m"}))},form=(...l)=>{const f=el("div",null,{className:"f"});f.append(...l.flat());b.append(f)},button=(t,f,c="")=>{const x=el("button",T(t),{className:c});x.onclick=f;return x},row=(...x)=>{const r=el("div",null,{className:"r"});r.append(...x);b.append(r)},told=()=>{drawFields();drawList();drawBoard()};
 if(!sel){h("Şema","Tetikleyiciden başlayıp soldan sağa çalışır.");for(const t of["Kutunun sağındaki noktayı başka kutuya sürükle: bağlanır. Boşluğa bırakırsan yeni adım eklersin.","Ekran görüntülerini buraya sürükle ya da yapıştır (⌘V). Her biri sırayla bir adım olur; içinde basılacak yeri işaretlersin.","Bağlantının ortasındaki + araya adım ekler, ✕ koparır.","Bağlı olmayan kutular çalışmaz."])b.append(el("p",T(t),{className:"m"}));return}
 if(sel==="start"){h("Sayfayı aç","Akış bu adresle başlar. Chrome profilini yukarıdan seç.");form(field(cur,["url","Başlangıç adresi",,"https://…"],"b",()=>{if(cur.url&&!/^https?:\/\//.test(cur.url))cur.url="https://"+cur.url;told()}));return}
 if(typeof sel==="string"){const k=sel;if(!TRIG[k]){sel=null;return drawSide()}h(TRIG[k][0],TRIG[k][1]);
  if(k==="dailyAt")form(field(cur,["dailyAt","Saat","time"],"b",told));if(k==="everyMin")form(field(cur,["everyMin","dakika","number"],"b",told),field(cur,["hours","Yalnız şu saatlerde",,"09:00-18:00"],"b",()=>{if(cur.hours&&!/^([01]?\d|2[0-3]):[0-5]\d\s*-\s*([01]?\d|2[0-3]):[0-5]\d$/.test(cur.hours))cur.hours="";told()}));if(k==="event")form(field(cur,["event","Olay adı"],"b",told));
  form(field(cur,["confirm","Önce bana sor","checkbox"],"b",told));b.append(el("small",T("Sen yokken de çalışacaksa bunu kapat.")));
  if(k==="enabled"||k==="event"){form(field(cur,["cooldownMin","İki çalışma arası en az (dk)","number"],"b",told))}
  row(button("Tetikleyiciyi kaldır",()=>{cur[k]=typeof cur[k]==="boolean"?false:k==="everyMin"?0:"";edit(()=>{drawFields();drawList()},null)}));return}
 const s=sel,p=spots().get(s);h(KIND[s.type][0],p.free?"Bağlı değil: bir kutunun çıkışından buraya çizgi çek.":"");
 if(PICS.includes(s.type)){if(s.image)b.append(el("img",null,{className:"pic",src:pic(s),alt:T("Aranan görüntü")}));row(button(s.image?"Yeniden işaretle":s.shot?"Yeri işaretle":"Ekran görüntüsü seç",()=>s.shot?openShot(s):pickFiles(s),s.image?"":"p"),...s.shot||s.image?[button("Başka görüntü",()=>pickFiles(s))]:[]);
  form(field(s,["text","Üstündeki yazı (isteğe bağlı)",,"Gönder"],"b",()=>{if(!s.text)delete s.text;drawSteps()}));b.append(el("small",T(s.image?"Görüntü bulunamazsa bu yazıyla aranır.":"Görüntü yerine yalnız yazıyla da bulunabilir.")))}
 const f=KIND[s.type][1];if(f.length)form(...f.map(d=>field(s,d,"b",()=>drawSteps())));
 row(button(s.off?"Adımı aç":"Adımı kapat",()=>edit(()=>{if(s.off)delete s.off;else s.off=true})),button("Altına kopyala",()=>edit(()=>{const c=structuredClone(s);const un=l=>l.forEach(x=>{delete x.at;for(const k of["steps","otherwise"])if(x[k])un(x[k])});un([c]);p.list.splice(p.i+1,0,c);sel=c})),button("Sil",()=>edit(()=>drop(s),null)))}
// ---- Adım listesi (kutu ekleme)
let menuAt=null;const closeMenu=()=>{$("bmenu").hidden=true;menuAt=null};
function openMenu(e,link,at){e?.stopPropagation?.();const r=$b.getBoundingClientRect(),x=e?.clientX||r.left+60,y=e?.clientY||r.top+60;menuAt={link,at};const m=$("bmenu");m.hidden=false;m.style.left=Math.max(6,Math.min(x-r.left,r.width-280))+"px";m.style.top=Math.max(6,Math.min(y-r.top,r.height-300))+"px";$("bq").value="";drawMenu();$("bq").focus({preventScroll:true})}
function drawMenu(){const q=$("bq").value,ok=(...t)=>finds(q,...t.map(x=>T(x))),L=$("bmenul"),item=(ico,name,sub,f,cls="")=>{const b=el("button",null,{className:"q "+cls});b.append(icon(ico),el("span",T(name)),el("small",T(sub)));b.onclick=f;return b};L.replaceChildren();
 const group=(g,l)=>{if(l.length)L.append(el("h3",T(g)),...l)},add=k=>()=>{const{link,at}=menuAt;closeMenu();const s=blank(k);edit(()=>insert(s,link,at),s)};
 if(!menuAt.link||menuAt.trig)group("Tetikleyici",Object.keys(TRIG).filter(k=>!cur[k]&&ok(...TRIG[k])).map(k=>item("trig",TRIG[k][0],TRIG[k][1],()=>{closeMenu();cur[k]={dailyAt:"09:00",everyMin:60,event:"basla"}[k]??true;edit(()=>{drawFields();drawList()},k)},"loop")));if(menuAt.trig)return;
 group("Ekran görüntüsüyle",[["click","Görüntüde gösterdiğin yere basar"],["type","Gösterdiğin alana yazar"],["select","Gösterdiğin menüden seçer"],["save","Gösterdiğin yerdeki yazıyı alır"],["waitImage","Gösterdiğin yer görünene kadar"]].filter(([k,d])=>ok(KIND[k][0],d)).map(([k,d])=>item(k,KIND[k][0],d,add(k),tone(k))));
 for(const[g,l]of MENU)group(g,l.filter(([k,d])=>ok(g,KIND[k][0],d)).map(([k,d])=>item(k,KIND[k][0],d,add(k),tone(k))));if(!L.firstChild)L.append(el("p",T("Eşleşen adım yok."),{className:"m"}))}
$("bq").oninput=drawMenu;$("bmenu").onpointerdown=e=>e.stopPropagation();$("bmenu").onkeydown=e=>{e.stopPropagation();if(e.key==="Escape")closeMenu();if(e.key==="Enter"&&e.target===$("bq"))$("bmenul").querySelector("button")?.click()};
$("badd").onclick=e=>{const l=cur.steps.at(-1);openMenu({clientX:e.clientX||1,clientY:e.clientY||1},isBox(sel)&&sel?{from:sel,port:"next"}:l&&!["break","continue"].includes(l.type)?{from:l,port:"next"}:l?null:{from:"start",port:"next"})};
$("btrig").onclick=e=>{openMenu(e,null);menuAt.trig=true;drawMenu()};
// ---- Fare ve dokunma
const world=e=>{const r=$b.getBoundingClientRect();return[(e.clientX-r.left-cam.x)/cam.k,(e.clientY-r.top-cam.y)/cam.k]};
$b.onpointerdown=e=>{if(e.button)return;closeMenu();const port=e.target.closest(".pt.out"),node=e.target.closest(".nd");if(e.target.closest(".wb"))return;e.preventDefault();node?.focus({preventScroll:true});const from=world(e),x=e.clientX,y=e.clientY,was={...cam};let moved=false,line,aim=null;
 const start=node&&!port&&isBox(node.key)&&pos(node.key),up=ev=>{removeEventListener("pointermove",mv);removeEventListener("pointerup",up);removeEventListener("pointercancel",up);$b.classList.remove("pan");held=false;line?.remove();const ok=ev.type==="pointerup";
  if(port){aim?.classList.remove("aim");const w=port.wire;if(!ok)return;if(!moved)return openMenu(ev,w);if(aim){if(isBox(aim.key))edit(()=>join(w.from,w.port,aim.key));return}const r=$b.getBoundingClientRect();if(ev.clientX>r.left&&ev.clientX<r.right&&ev.clientY>r.top&&ev.clientY<r.bottom){const a=world(ev);openMenu(ev,w,[Math.round(a[0]),Math.round(a[1]-TOP)])}return}
  if(node){if(!moved){if(node.key==="hand"){openMenu(ev,null);menuAt.trig=true;drawMenu();return}sel=node.key;drawBoard();return}if(start){edit(()=>{freeze()})}return}
  if(!moved){sel=null;drawBoard()}};
 const mv=ev=>{const dx=ev.clientX-x,dy=ev.clientY-y;if(!moved&&Math.hypot(dx,dy)<5)return;moved=true;held=true;const at=world(ev);
  if(port){if(!line){line=svg("path",{class:"temp"});wires.append(line)}const n=port.closest(".nd"),k=n.key,a=[pos(k)[0]+NW,pos(k)[1]+parseFloat(port.style.top)+8];line.setAttribute("d",curve(a,at));const over=document.elementFromPoint(ev.clientX,ev.clientY)?.closest(".nd"),t=over&&over!==n&&isBox(over.key)?over:null;if(t!==aim){aim?.classList.remove("aim");t?.classList.add("aim");aim=t}return}
  if(start){where.set(node.key,[start[0]+at[0]-from[0],start[1]+at[1]-from[1]]);drawBoard();return}
  $b.classList.add("pan");cam={...cam,x:was.x+dx,y:was.y+dy};camera()};
 addEventListener("pointermove",mv);addEventListener("pointerup",up);addEventListener("pointercancel",up)};
const zoom=(k,cx,cy)=>{k=Math.min(1.6,Math.max(.25,k));cam={x:cx-(cx-cam.x)*k/cam.k,y:cy-(cy-cam.y)*k/cam.k,k};camera()};
$b.addEventListener("wheel",e=>{if(e.target.closest("#bmenu"))return;e.preventDefault();const r=$b.getBoundingClientRect();if(e.ctrlKey||e.metaKey)zoom(cam.k*Math.exp(-e.deltaY/300),e.clientX-r.left,e.clientY-r.top);else{cam.x-=e.deltaX;cam.y-=e.deltaY;camera()}},{passive:false});
$b.onkeydown=e=>{const n=e.target.closest(".nd");if(!n||e.target!==n)return;if(e.key==="Enter"||e.key===" "){e.preventDefault();if(n.key==="hand")return $("btrig").click();sel=n.key;drawBoard();[...layer.querySelectorAll(".nd")].find(d=>d.key===sel)?.focus({preventScroll:true})}if((e.key==="Delete"||e.key==="Backspace")&&isBox(n.key)){e.preventDefault();edit(()=>drop(n.key),null)}};
$("bin").onclick=()=>zoom(cam.k*1.2,$b.clientWidth/2,$b.clientHeight/2);$("bout").onclick=()=>zoom(cam.k/1.2,$b.clientWidth/2,$b.clientHeight/2);
function fit(){if($("board").hidden||!cur||!$b.clientWidth)return;const a=[...where].map(([s,p])=>[p[0],p[1],p[0]+NW,p[1]+(isBox(s)?tall(s):56)]),x=Math.min(...a.map(r=>r[0])),y=Math.min(...a.map(r=>r[1])),w=Math.max(...a.map(r=>r[2]))-x,h=Math.max(...a.map(r=>r[3]))-y,k=Math.min(1,Math.max(.45,Math.min(($b.clientWidth-60)/w,($b.clientHeight-60)/h)));cam={k,x:Math.max(30,($b.clientWidth-w*k)/2)-x*k,y:Math.max(30,($b.clientHeight-h*k)/2)-y*k};camera()}
$("bfit").onclick=fit;$("btidy").onclick=()=>edit(()=>{for(const s of spots().keys())delete s.at}).then(()=>fit());
// ---- Ekran görüntüleri
let wantFor=null,mk=null;const readAs=(b,how)=>new Promise((ok,bad)=>{const r=new FileReader();r.onload=()=>ok(r.result);r.onerror=bad;r[how](b)}),load=src=>new Promise((ok,bad)=>{const i=new Image();i.onload=()=>ok(i);i.onerror=()=>bad(Error(T("Bu dosya bir görüntü değil.")));i.src=src});
const pickFiles=s=>{wantFor=s||null;$("bfile").multiple=!s;$("bfile").value="";$("bfile").click()};
/// Görüntü bu bilgisayarda kalır: aslı işaretlemede, küçüğü yeniden işaretlemek için saklanır.
const originals=new Map();
async function keepShot(file){const img=await load(await readAs(file,"readAsDataURL")),k=Math.min(1,2400/img.naturalWidth),c=el("canvas",null,{width:Math.round(img.naturalWidth*k),height:Math.round(img.naturalHeight*k)});c.getContext("2d").drawImage(img,0,0,c.width,c.height);const{id}=await api("imageput",{data:c.toDataURL("image/jpeg",.92)});originals.set(id,img);return id}
/// Birden çok görüntü çekildikleri sırayla uç uca eklenir.
const addShots=(files,to)=>go(async()=>{const l=[...files].filter(f=>f.type.startsWith("image/"));if(!l.length)no("Bu dosya bir görüntü değil.");if(to){const id=await keepShot(l[0]);to=wantFor;to.shot=id;delete to.image;delete to.area;delete to.spot;drawSteps();await save();openShot(to);return""}
 l.sort((a,b)=>a.lastModified-b.lastModified||a.name.localeCompare(b.name,"tr",{numeric:true}));const made=[];for(const f of l){const s=blank("click");s.shot=await keepShot(f);made.push(s)}
 freezeIf();const at=isBox(sel)&&sel&&spots().get(sel);if(at)at.list.splice(at.i+1,0,...made);else cur.steps.push(...made);sel=made[0];drawSteps();await save();fit();openShot(made[0]);return made.length>1?T("{0} görüntü eklendi. Sırayla yerlerini işaretle.",made.length):""},"Görüntüler ekleniyor…")();
$("bfile").onchange=e=>addShots(e.target.files,wantFor);$("bshot").onclick=()=>pickFiles();
$b.ondragover=e=>{if([...e.dataTransfer.types].includes("Files")){e.preventDefault();$b.classList.add("drop")}};$b.ondragleave=()=>$b.classList.remove("drop");$b.ondrop=e=>{$b.classList.remove("drop");if(!e.dataTransfer.files.length)return;e.preventDefault();addShots(e.dataTransfer.files)};
addEventListener("paste",e=>{const f=[...e.clipboardData?.files||[]];if($("board").hidden||!cur||$("shotd").open||!f.length)return;e.preventDefault();addShots(f)});
async function openShot(s){let img=originals.get(s.shot);if(!img)try{img=await load((await api("imageget",{id:s.shot})).data)}catch{return tell(T("Bu adımın ekran görüntüsü artık yok; “Başka görüntü” ile yeniden seç."),true)}
 mk={s,img,area:s.area?[...s.area]:null,spot:s.spot?[...s.spot]:[.5,.5]};$("shoti").src=img.src;$("shotk").value=PICS.includes(s.type)?s.type:"click";$("shotv").value=s.type==="save"?s.name||"":s.value||"";$("shott").value=s.text||"";drawShot();if(!$("shotd").open)$("shotd").showModal();requestAnimationFrame(()=>{if(mk.area){const w=$("shotw");w.scrollTop=mk.area[1]*$("shots").clientHeight-w.clientHeight/2}else $("shotw").scrollTop=0})}
function drawShot(){const a=mk.area,k=$("shotk").value,n=unmarked().length;$("shotb").hidden=$("shotp").hidden=!a;if(a){const pc=v=>v*100+"%";Object.assign($("shotb").style,{left:pc(a[0]),top:pc(a[1]),width:pc(a[2]),height:pc(a[3])});Object.assign($("shotp").style,{left:pc(a[0]+a[2]*mk.spot[0]),top:pc(a[1]+a[3]*mk.spot[1])})}
 $("shotvl").hidden=!["type","select","save"].includes(k);$("shotvn").textContent=T({type:"Yazılacak değer",select:"Seçilecek seçenek",save:"Kayıt adı"}[k]||"");$("shotv").type=k==="save"?"text":"password";$("shotok").textContent=T(n>1||n===1&&mk.s.image?"Kaydet ve sıradakine geç":"Kaydet");$("shotok").disabled=!a}
const unmarked=()=>[...spots().values()].map(p=>p.s).filter(s=>s.shot&&!s.image);
$("shotk").onchange=drawShot;$("shotx").onclick=()=>$("shotd").close();
$("shots").onpointerdown=e=>{if(e.button)return;e.preventDefault();const r=$("shots").getBoundingClientRect(),clip=v=>Math.min(1,Math.max(0,v)),at=v=>[clip((v.clientX-r.left)/r.width),clip((v.clientY-r.top)/r.height)],a=at(e),was=mk.area;let drew=false;
 const mv=v=>{const b=at(v);if(!drew&&Math.hypot(v.clientX-e.clientX,v.clientY-e.clientY)<5)return;drew=true;mk.area=[Math.min(a[0],b[0]),Math.min(a[1],b[1]),Math.abs(a[0]-b[0]),Math.abs(a[1]-b[1])];mk.spot=[.5,.5];drawShot()},up=()=>{removeEventListener("pointermove",mv);removeEventListener("pointerup",up);if(drew)return;
  // Kutunun içine tıklamak basılacak noktayı taşır; dışına tıklamak o noktanın çevresinde kutu açar.
  if(was&&a[0]>was[0]&&a[0]<was[0]+was[2]&&a[1]>was[1]&&a[1]<was[1]+was[3])mk.spot=[(a[0]-was[0])/was[2],(a[1]-was[1])/was[3]];else{const w=.1,h=Math.min(.5,.028*r.width/r.height),x=Math.min(1-w,Math.max(0,a[0]-w/2)),y=Math.min(1-h,Math.max(0,a[1]-h/2));mk.area=[x,y,w,h];mk.spot=[(a[0]-x)/w,(a[1]-y)/h]}drawShot()};addEventListener("pointermove",mv);addEventListener("pointerup",up)};
/// İşaretlenen parça, aslının çözünürlüğünde kesilir.
function crop(){const{img,area:[x,y,w,h]}=mk,W=img.naturalWidth,H=img.naturalHeight,c=el("canvas",null,{width:Math.round(w*W),height:Math.round(h*H)});if(c.width<12||c.height<12)no("İşaretlediğin yer çok küçük; düğmenin tamamını al.");if(c.width*c.height>9e5)no("İşaretlediğin yer çok büyük; yalnız basılacak düğmeyi ve çevresini al.");const g=c.getContext("2d");g.drawImage(img,Math.round(x*W),Math.round(y*H),c.width,c.height,0,0,c.width,c.height);
 const d=g.getImageData(0,0,c.width,c.height).data;let n=0,m=0,q=0;for(let i=0;i<d.length;i+=4){const v=.299*d[i]+.587*d[i+1]+.114*d[i+2];n++;m+=v;q+=v*v}if(Math.sqrt(q/n-(m/n)**2)<6)no("Burası düz renk; üstünde yazı ya da simge olan bir yer işaretle.");return c.toDataURL("image/png").split(",")[1]}
$("shotf").onsubmit=e=>{e.preventDefault();go(async()=>{const{s}=mk,k=$("shotk").value,v=$("shotv").value;$("shote").textContent="";let image;try{image=crop()}catch(x){$("shote").textContent=x.message;return""}
 if(k==="save"&&!v.trim()){$("shote").textContent=T("Kayda bir ad ver.");return""}
 // Türü değişen adımın eski alanları kalmasın.
 if(k!==s.type){for(const x of Object.keys(s))if(!["shot","at","off"].includes(x))delete s[x];Object.assign(s,blank(k))}for(const x of["selector","x","y"])delete s[x];s.item=false;Object.assign(s,{image,area:mk.area,spot:mk.spot,label:""});const t=$("shott").value.trim();if(t)s.text=t;else delete s.text;if(k==="save")s.name=v.trim();else if(k==="type"||k==="select")s.value=v;
 sel=s;drawSteps();await save();const n=unmarked()[0];if(n){sel=n;await openShot(n)}else $("shotd").close();drawBoard();return""},"")()};
/// Kayıttan dönen akışta adımlar yeni nesnelerdir: seçili kutu ve görüntü bekleyen adım onlara taşınır.
const moved=(s,t)=>{if(sel===s)sel=t;if(wantFor===s)wantFor=t};
/// Şemada bir iş sürerken dosyadan gelen hal beklenir.
const busyBoard=()=>held||!!menuAt||$("shotd").open;
// ---- Görünüm seçimi
let look=/(?:^|; )limit_akis_gorunum=(\w+)/.exec(document.cookie)?.[1]||"sema";
function views(){const on=!!cur&&tab==null&&look==="sema",was=$("board").hidden;$("board").hidden=!on;$("lview").hidden=on;$("vseg").hidden=tab!=null;document.querySelectorAll("[data-view]").forEach(b=>b.setAttribute("aria-pressed",b.dataset.view===look));if(!on)return closeMenu();const k=cur.id;drawBoard();if(was||shape_!==k){shape_=k;sel=null;drawBoard();fit()}}
function setView(v){look=v;document.cookie=`limit_akis_gorunum=${v};max-age=31536000;path=/;SameSite=Strict`;views()}
document.querySelectorAll("[data-view]").forEach(b=>b.onclick=()=>setView(b.dataset.view));
