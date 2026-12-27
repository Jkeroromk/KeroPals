// One exposure sheet drives the preview and the native desktop companion.
// Times are milliseconds. A bridge starts at the last fractional exposure.
export function createTimeline(){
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
  // Standalone look ends upright. Only the preview reel continues into work.
  const after={look:3,work:2,wave:4,nap:0,rest:0,busy:8,agent:8,hello:0,stopped:0,drowsy:7,asleep:7,ponder:16,ask:14};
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
  let last={a:0,b:0,p:0},smoothMode=true;
  const lives={sleep:1890,gleam:760,L:168,R:168};
  const clamp=x=>Math.max(0,Math.min(1,x));
  const ease=x=>x*x*(3-2*x);
  function travel(pose,b,ms){
    const a=pose.id,d=pose.end-pose.start,t=ms-pose.start;
    if(pose.bridge){
      const e=pose.bridge;
      return {a:e.a,b:e.b,p:e.start+(1-e.start)*t/d};
    }
    if(a===7&&b===7)return {a,b:6,p:.155*Math.sin(t/d*Math.PI)**2};
    if(a===b)return {a,b,p:0,hold:d-t};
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
    return {a,b,p,hold:Math.max(0,d-motion-t)};
  }
  function exposure(a,b,p){
    if(!smoothMode||a===b||p<=0)return {l:poses[a],r:poses[a],q:0};
    const strip=edges[a].get(b);
    if(!strip)throw Error('Missing motion edge '+a+' / '+b);
    const sub=clamp(p)*8,whole=Math.min(7,Math.floor(sub));
    return {l:strip[whole],r:strip[whole+1],q:sub-whole};
  }
  function sample(track,ms){
    const index=track.sheet.findIndex(f=>ms<f.end);
    const pose=track.sheet[index]||track.sheet.at(-1);
    const state=travel(pose,track.sheet[index+1]?.id??track.tail,ms);
    const {a,b,p}=state;
    last=smoothMode?state:{a,b:a,p:0};
    const cues=track.marks.filter(m=>ms>=m.at && ms-m.at<lives[m.cue]);
    const {l,r,q}=exposure(a,b,p);
    const code=(l*320+r)*320+Math.round(q*255);
    const id=smoothMode&&p>=.5?b:a;
    const lift=hand=>(1-last.p)*hand(a)+last.p*hand(b);
    const keys=lift(i=>+(i>=8&&i<=11));
    const pressure=['L','R'].map(side=>{
      const cue=cues.find(m=>m.cue===side);
      return cue?1-ease(clamp((ms-cue.at-33)/135)):0;
    });
    const feet=[(1-keys)*(.78-.62*lift(i=>+(i===16||i===18))),
                (1-keys)*(.76-.60*lift(i=>+(i>12&&i!==16)))];
    return {pose,cues,l,r,q,code,id,last,keys,pressure,feet};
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
  function smooth(on){smoothMode=on}
  function resume(state){last=state}
  return {sample,startAction,reel,smooth,resume,straight:poses[3]};
}
