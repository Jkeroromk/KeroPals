/* Hand-authored exposure sheet, milliseconds. Each drawing keeps a planted paw
   on the 297/313 contact plane. The actor never scales or drifts between poses. */
import {drawKeyboard,keyboardSkins} from '../../src/engine/keyboard.js';
import {anchorAt} from '../../src/props/anchors.js';
import {drawAccessories} from '../../src/props/items.js';

export function createDoudou(scene, atlas, options={}) {
  // look: what the companion wears. skin = keyboard skin, equipped = item ids.
  const look={skin:keyboardSkins.cream,equipped:[],itemOptions:{},character:'doudou',clock:0,keyLight:null,...options.look};
  const scale=options.scale||1;
  const size=313, pad=70;
  const canvas=scene.querySelector('canvas');
  // Never clear the visible WebView surface between keyboard and body passes.
  // Keep the last complete pose on screen until the next one is ready.
  const frame=document.createElement('canvas');
  const ctx=frame.getContext('2d');
  const display=canvas.getContext('2d');
  // 16 thinking, 17 head scratch, 18 surprised live in a small second atlas
  // (ids >= 1000): row e holds seven in-betweens from pose 3, then the key pose.
  const poses=[96,88,80,32,24,16,8,0,40,48,56,64,104,112,120,128,1007,1015,1023];
  // Precomputed camera exposures. Each edge contains seven synthesized
  // drawings plus its two endpoints. Identical endpoints share an atlas cell.
  const spine=[[7,6],[6,5],[5,4],[4,3],[3,8],[8,9],[9,10],[10,11],[11,8],
               [3,2],[2,1],[1,0],[2,12],[12,13],[13,14],[14,15]];
  const edges=Array.from({length:poses.length},()=>new Map());
  spine.forEach(([a,b],i)=>{
    const strip=Array.from({length:9},(_,j)=>j===0?poses[a]:j===8?poses[b]:i*8+j);
    edges[a].set(b,strip);edges[b].set(a,[...strip].reverse());
  });
  for(let e=0;e<3;e++){
    const strip=Array.from({length:9},(_,j)=>j===0?poses[3]:1000+e*8+j-1);
    edges[3].set(16+e,strip);edges[16+e].set(3,[...strip].reverse());
  }
  let extra=options.extra||null;
  let cell=atlas.width/12;
  const layer=document.createElement('canvas');
  layer.width=layer.height=320;
  const g=layer.getContext('2d');
  function stamp(id,weight) {
    g.globalAlpha=weight;
    if(id>=1000){
      // Without the extra atlas the new poses fall back to the straight pose.
      if(!extra)id=poses[3];
      else{
        const k=id-1000,c=extra.width/8;
        g.drawImage(extra,(k%8)*c,Math.floor(k/8)*c,c,c,0,0,320,320);
        return;
      }
    }
    g.drawImage(atlas,(id%12)*cell,Math.floor(id/12)*cell,cell,cell,0,0,320,320);
  }
  frame.width=frame.height=canvas.width=canvas.height=(size+pad*2)*scale;
  display.globalCompositeOperation='copy';
  ctx.scale(scale,scale);
  ctx.translate(pad,pad);
  const blink=[[4,38],[5,36],[6,64],[5,48],[4,50]];
  const clips={
    look:[[0,805],[1,108],[2,78],[3,265],...blink,[3,340]],
    work:[[8,180],[9,122],[10,86,'L'],[11,126],[8,86,'R'],
          [9,106],[10,100,'L'],[11,110],[8,240,'R'],
          [9,123],[10,90,'L'],[11,110],[8,75,'R'],
          [9,120],[10,100,'L'],[11,125],[8,285,'R'],[3,178]],
    wave:[[2,88],[12,186],[13,105],[14,111],[15,515,'gleam'],
          [14,112],[13,95],[12,225],[2,92],[3,250]],
    nap:[[4,162],[5,170],[4,105],[3,280],[4,180],[5,230],[6,230],[7,1840,'sleep'],
         [6,145],[5,106],[4,88],[3,300],[2,100],[1,136],[0,355]]
  };
  const repeat=['look','work','wave','nap'];
  // The preview is a reel. The installed companion responds to the host and
  // loops a single action until typing, click or agent status changes it.
  clips.rest=[...clips.look.slice(0,-1),[3,1380],[2,134],[1,163],[0,1850]];
  clips.busy=clips.work.slice(0,-1);
  clips.agent=[...clips.busy,...clips.busy,[3,210],[16,1250],[3,210],[8,150]];
  clips.hello=[...clips.wave.slice(0,-1),[3,170],[2,110],[1,120],[0,350]];
  clips.stopped=[[3,120],[18,860],[3,230],[17,1750],[3,300],[2,115],[1,150],[0,450]];
  clips.drowsy=clips.nap.slice(0,8);
  clips.asleep=[[7,3510,'sleep']];
  // 4.0 moods. Until the new key poses land these reuse the finished art:
  // thinking tilts the head slowly, approval raises a paw and holds it.
  clips.ponder=[[3,150],[16,3400],[3,200],[2,260],[3,170],[16,2900]];
  clips.ask=[[2,120],[12,160],[13,140],[14,2200],[13,180],[14,1900]];
  const after={look:8,work:2,wave:4,nap:0,rest:0,busy:8,agent:8,hello:0,stopped:0,drowsy:7,asleep:7,ponder:16,ask:14};
  function sequence(names,bridge=[]) {
    let t=0;
    const sheet=[],marks=[],times={};
    function expose(action,[id,ms,cue]) {
      if(cue)marks.push({at:t,cue});
      sheet.push({action,id,start:t,end:t+=ms});
    }
    for(const item of bridge){
      expose(names[0],[item.a,item.ms]);
      sheet.at(-1).bridge=item;
    }
    for(const name of names) {
      times[name]=t;
      for(const item of clips[name])expose(name,item);
    }
    return {sheet,marks,times,duration:t,tail:after[names.at(-1)]};
  }
  const reel=sequence(repeat);
  let prior='', paintedFX=false,last={a:0,b:0,p:0},smoothMode=true;
  const curve=x=>Math.sin(Math.PI*x);
  function sparkle(x,y,r,angle,tint) {
    ctx.save();
    ctx.translate(x,y);ctx.rotate(angle);
    ctx.fillStyle=tint;
    ctx.shadowColor=tint;ctx.shadowBlur=7;
    ctx.beginPath();
    ctx.moveTo(0,-r);
    for(let j=0;j<4;j++) {
      ctx.quadraticCurveTo(r*.13,-r*.13,r*.78,0);
      ctx.rotate(Math.PI*.5);
    }
    ctx.fill();ctx.restore();
  }
  function contact(x,y,w,h,strength){
    ctx.save();ctx.translate(x,y);ctx.scale(w,h);
    const ink=ctx.createRadialGradient(0,0,0,0,0,1);
    ink.addColorStop(0,'rgba(0,6,15,'+strength+')');
    ink.addColorStop(1,'rgba(0,6,15,0)');
    ctx.fillStyle=ink;ctx.fillRect(-1,-1,2,2);ctx.restore();
  }
  // Keyboard skins and accessories live in their own modules. Geometry and
  // paw-contact timing are unchanged from 3.4.
  const keyboard=(amount,press,front)=>drawKeyboard(ctx,amount,press,front,look.skin,look.clock,look.keyLight);
  function effects(cue,age) {
    if(cue==='gleam') {
      for(const [x,y,r,delay] of [[301,138,16,0],[329,155,9,122],[26,95,10,220]]) {
        const p=(age-delay)/535;
        if(p>0 && p<1)sparkle(x,y-20*p,r*curve(p),p*.48-.24,'#ffe1a1');
      }
    }
    if(cue==='sleep'){
      for(let k=0;k<3;k++){
        const p=(age-365*k)/1160;
        if(p<=0||p>=1)continue;
        ctx.save();
        ctx.globalAlpha=.94*curve(p)**.7;
        ctx.translate(27-47*p+7*Math.sin(p*5),122-110*p);
        ctx.rotate(-.21+.22*Math.sin(7*p));
        ctx.font='600 '+(17+p*16)+'px "Segoe UI",sans-serif';
        ctx.textAlign='center';ctx.fillStyle='#ade2ff';
        ctx.fillText('z',0,0);
        ctx.restore();
      }
    }
  }
  // Render into the same back buffer as the keys. The highlight blooms
  // locally and the sparks drift outward, clear of the actor's face.
  function keystroke(right,age,strength){
    const sign=right?1:-1,x=right?218:112
    const tint=right?'#b5f7ff':'#ffe5a5'
    ctx.save()
    if(age<200){
      const t=age/200
      ctx.globalAlpha=strength*.76*Math.sin(Math.PI*Math.sqrt(t))
      const glow=ctx.createRadialGradient(x,285,1,x,285,37)
      glow.addColorStop(0,'#fffefa')
      glow.addColorStop(.38,tint)
      glow.addColorStop(1,tint+'00')
      ctx.fillStyle=glow
      ctx.fillRect(x-37,248,74,74)
    }
    for(let i=0;i<2;i++){
      const t=(age-i*75)/(i?370:510)
      if(t<=0||t>=1)continue
      const arc=1-(1-t)**2
      ctx.globalAlpha=strength*Math.sin(t*Math.PI)**.8
      sparkle(x+sign*((i?46:15)+(i?75:114)*arc),
        278-(i?52:94)*arc+13*t*t,(i?9:16)*Math.sin(t*Math.PI)**.7,
        sign*(.12+.74*t),i?'#fff9e8':tint)
    }
    ctx.restore()
  }
  let lastTap=null
  const lives={sleep:1890,gleam:760,L:510,R:510};
  const clamp=x=>Math.max(0,Math.min(1,x));
  const ease=x=>x*x*(3-2*x);
  function travel(pose,b,ms){
    const a=pose.id,d=pose.end-pose.start,t=ms-pose.start;
    if(pose.bridge){
      const e=pose.bridge;
      return {a:e.a,b:e.b,p:e.start+(1-e.start)*t/d};
    }
    if(a===7&&b===7)return {a,b:6,p:.155*Math.sin(t/d*Math.PI)**2};
    if(a===b)return {a,b,p:0};
    if(a===7&&d>1000){
      // The sleepy head lifts slightly, then settles before opening its eyes.
      if(t<d-205)return {a,b,p:.168*Math.sin(t/(d-205)*Math.PI)**2};
    }
    let motion=d,curve=.55;
    if(a===0&&d>500){motion=235;curve=.77}
    if(a===3&&d>160){motion=b===4?(pose.action==='nap'?158:53):Math.min(168,d);curve=.69}
    if(a===7&&d>1000)motion=205;
    if(a===15&&d>185){motion=112;curve=.55}
    if(a===8&&d>160){motion=b===3?154:131;curve=.82}
    if(a>=16&&d>200){motion=a===18?150:190;curve=.6}
    if(a===3&&b>=16){motion=Math.min(b===18?120:190,d);curve=.6}
    if(a===9||a===11)curve=.49;
    if(a===10)curve=.55;
    if(a===13||a===14||a===12)curve=.33;
    if((a<=2&&b<=3)|| (a>=4&&a<=6))curve=.25;
    const x=clamp((t-d+motion)/motion);
    let p=x*(1-curve)+curve*ease(x);
    if(a===0&&b===1)p=x*x*(1.8-.8*x);
    if((a===8||a===10)&&(b===9||b===11))p=x*(1.62-.62*x);
    if((a===9||a===11)&&(b===8||b===10))p=x*(.29+.71*x);
    return {a,b,p};
  }
  function exposure(a,b,p){
    if(!smoothMode||a===b||p<=0)return {l:poses[a],r:poses[a],q:0};
    const strip=edges[a].get(b);
    if(!strip)throw Error('Missing motion edge '+a+' / '+b);
    const sub=clamp(p)*8,whole=Math.min(7,Math.floor(sub));
    return {l:strip[whole],r:strip[whole+1],q:sub-whole};
  }
  function paint(track,ms,clock){
    look.clock=clock??ms;
    const index=track.sheet.findIndex(f=>ms<f.end);
    const pose=track.sheet[index]||track.sheet.at(-1);
    const state=travel(pose,track.sheet[index+1]?.id??track.tail,ms);
    const {a,b,p}=state;
    last=smoothMode?state:{a,b:a,p:0};
    const cues=track.marks.filter(m=>ms>=m.at && ms-m.at<lives[m.cue]);
    const {l,r,q}=exposure(a,b,p);
    const code=(l*320+r)*320+Math.round(q*255);
    const id=smoothMode&&p>=.5?b:a;
    const live=look.skin.rgb&&!look.keyLight&&(last.a>=8&&last.a<=11||last.b>=8&&last.b<=11);
    if(code!==prior||paintedFX||cues.length||live||look.dirty){
      look.dirty=false;
      ctx.clearRect(-pad,-pad,canvas.width,canvas.height);
      const lift=hand=>(1-last.p)*hand(a)+last.p*hand(b);
      contact(164,299,135,10,.66);
      const keys=lift(i=>+(i>=8&&i<=11));
      const pressure=['L','R'].map(side=>{
        const cue=cues.find(m=>m.cue===side && ms-m.at<168);
        return cue?1-ease(clamp((ms-cue.at-33)/135)):0;
      });
      contact(139,301,43,9,(1-keys)*(.78-.62*lift(i=>+(i===16||i===18))));
      contact(206,301,44,9,(1-keys)*(.76-.60*lift(i=>+(i>12&&i!==16))));
      keyboard(keys,pressure,false);
      if(code!==prior){
        g.clearRect(0,0,320,320);
        g.globalCompositeOperation='source-over';
        stamp(l,1-q);
        if(q>0){g.globalCompositeOperation='lighter';stamp(r,q)}
      }
      ctx.drawImage(layer,-4,-4-28*keys,320,320);
      if(look.equipped.length){
        const anchor=anchorAt(look.character,last.a,last.b,last.p);
        ctx.save();ctx.translate(0,-28*keys);
        drawAccessories(ctx,anchor,look.equipped,look.itemOptions);
        if(anchor.occl){
          // A raised paw passes in front of head accessories.
          ctx.beginPath();anchor.occl.forEach(([x,y],i)=>i?ctx.lineTo(x,y):ctx.moveTo(x,y));ctx.closePath();
          ctx.clip();ctx.drawImage(layer,-4,-4,320,320);
        }
        ctx.restore();
      }
      keyboard(keys,pressure,true);
      const keyboardState=keys>.99?'up':keys>0?'moving':'away';
      if(scene.dataset.keys!==keyboardState)scene.dataset.keys=keyboardState;
      for(const mark of cues){
        const age=ms-mark.at
        if(mark.cue==='L'||mark.cue==='R'){
          const right=mark.cue==='R'
          if(look.typingFx && look.effects!==false)keystroke(right,age,keys)
          if(mark!==lastTap && age<100){
            lastTap=mark
            look.onTap?.(right,pose.action)
          }
        }else if(look.effects!==false)effects(mark.cue,age)
      }
      display.drawImage(frame,0,0);
      paintedFX=cues.length>0;
      prior=code;
      if(scene.dataset.pose!==String(id))scene.dataset.pose=id;
    }
    if(scene.dataset.action!==pose.action)scene.dataset.action=pose.action;
    return {id:pose.id,action:pose.action,l,r,q,code};
  }
  function route(from,to){
    const stack=[[from]],seen=new Set([from]);
    for(const path of stack){
      const id=path.at(-1);
      if(id===to)return path;
      for(const n of edges[id].keys())if(!seen.has(n)){
        stack.push([...path,n]);seen.add(n);
      }
    }
  }
  function startAction(name){
    // Connect from the exact fractional exposure being displayed. A click
    // halfway through a blink must not teleport to an unrelated home pose.
    const target=clips[name][0][0];
    const left=route(last.a,target),right=route(last.b,target);
    const forward=right.length+1-last.p<left.length+last.p;
    const path=forward?right:left;
    const bridge=[];
    if(last.a!==last.b){
      const step=forward?last.p:1-last.p;
      if(step<.999)bridge.push({a:forward?last.a:last.b,b:path[0],start:step,ms:(1-step)*68});
    }
    for(let i=1;i<path.length;i++){
      const a=path[i-1],b=path[i];
      bridge.push({a,b,start:0,ms:(a===3&&b===8||a===8&&b===3)?116:66});
    }
    return sequence([name],bridge);
  }
  function smooth(on){smoothMode=on;prior=-1;}
  function still(id){
    return paint({sheet:[{id,action:'still',start:0,end:100}],marks:[],tail:id},0);
  }
  function setAtlas(next,nextExtra=null){
    atlas=next;cell=next.width/12;extra=nextExtra;prior=-1;
  }
  function dress(next){Object.assign(look,next);look.dirty=true;prior=-1}
  return {reel,paint,startAction,smooth,still,setAtlas,dress,look};
}
