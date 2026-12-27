// Mini mechanical keyboard, drawn in the 453 px actor space used by the player.
// The rear rows sit behind the companion, the front lip and space bar in front.
// Every skin keeps the same geometry so paw contacts stay frame-accurate.

export const keyboardSkins={
  cream:{
    shell:['#fff5e8','#ffc1a2','#ad5e47'],top:['#fff2da','#e4a287','#ffd4b8'],plate:'#93625e',
    sides:['#c58176','#cca998','#bc5233'],caps:['#ffc5b1',null,'#ff8158'],ceramic:['#fffaf1','#f7e5de','#fffbef'],
    pressed:'#ffe481',shine:'#fffaf4bd',shadow:'#85504b88',legend:['#a26e6466','#a26e6466','#fffde6'],
    lip:['#ffddbf','#dd9076'],glow:'#ff9d50',spark:'#fff9b4'
  },
  sakura:{
    shell:['#fff0f4','#ffbfd0','#b45c78'],top:['#fff2f6','#eaa2b8','#ffd3e0'],plate:'#94566a',
    sides:['#cf7f97','#d8aebb','#c4506f'],caps:['#ffc2d3',null,'#ff86a8'],ceramic:['#fffafc','#fbe3ea','#fffafd'],
    pressed:'#fff0a8',shine:'#fffafcc4',shadow:'#86475b88',legend:['#a8667a66','#a8667a66','#fff3f7'],
    lip:['#ffdce6','#df8ba5'],glow:'#ff8fb4',spark:'#fff6fb'
  },
  midnight:{
    shell:['#4a5873','#26314a','#0b1221'],top:['#53627f','#2b3854','#3a4762'],plate:'#0a0f1b',
    sides:['#1c263a','#222c40','#0f3d5c'],caps:['#3a4864',null,'#2c88c4'],ceramic:['#4c5a76','#39465f','#46536d'],
    pressed:'#9be0ff',shine:'#ffffff2e',shadow:'#00000088',legend:['#c9dcf533','#c9dcf533','#d9f3ff'],
    lip:['#3c4a66','#151d2e'],glow:'#59c8ff',spark:'#d8f4ff'
  },
  rgb:{
    shell:['#3a4257','#1b2132','#07090f'],top:['#434c63','#20283a','#2c3447'],plate:'#05070c',
    sides:['#151b28','#191f2d','#151b28'],caps:['#2a3246',null,'#2a3246'],ceramic:['#323a4f','#262d40','#2f374b'],
    pressed:'#ffffff',shine:'#ffffff26',shadow:'#00000099',legend:['#ffffff30','#ffffff30','#ffffff60'],
    lip:['#2f374c','#0d111b'],glow:'#7f6bff',spark:'#ffffff',rgb:true
  }
};

const hue=(h,s=96,l=62,a=1)=>`hsla(${h},${s}%,${l}%,${a})`;

// The desktop player reuses the same keys for minutes during an AI reply.
// Keep a bounded sheet for the static skin. Entry/exit, two-key chords and
// rainbow lighting still go through the full vector painter.
export function cachedKeyboard(){
  const steps=12,w=288,h=80,left=21,top=238;
  let sheet,skin;
  const ready=new Set();
  return (ctx,amount,press,front,next,clock,accent)=>{
    if(amount<=0)return;
    if(amount!==1 || next.rgb || (press[0]>0 && press[1]>0)){
      drawKeyboard(ctx,amount,press,front,next,clock,accent);
      return;
    }
    if(!sheet){
      sheet=document.createElement('canvas');
      sheet.width=5*w;
      sheet.height=10*h;
    }
    const g=sheet.getContext('2d');
    if(skin!==next){
      skin=next;
      ready.clear();
      g.clearRect(0,0,sheet.width,sheet.height);
    }
    // One neutral and 12 depths per hand. At 168px the maximum key travel
    // error is less than 0.07 CSS pixels.
    const l=Math.round(press[0]*steps),r=Math.round(press[1]*steps);
    const tile=(front?25:0)+(r?steps+r:l);
    const x=(tile%5)*w,y=Math.floor(tile/5)*h;
    if(!ready.has(tile)){
      g.save();
      g.translate(x-left,y-top);
      drawKeyboard(g,1,[l/steps,r/steps],front,skin,clock,accent);
      g.restore();
      ready.add(tile);
    }
    ctx.drawImage(sheet,x,y,w,h,left,top,w,h);
  };
}

export function drawKeyboard(ctx,amount,press,front,skin=keyboardSkins.cream,clock=0,accent){
  if(amount<=0)return;
  ctx.save();
  ctx.globalAlpha=amount;
  ctx.translate(165,298);
  ctx.scale(.78+.22*amount,amount);
  ctx.translate(-165,-298);
  const box=(x,y,w,h,r,color)=>{
    ctx.fillStyle=color;
    ctx.beginPath();ctx.roundRect(x,y,w,h,r);ctx.fill();
  };
  const grad=(y,h,colors)=>{
    const g=ctx.createLinearGradient(0,y,0,y+h);
    colors.forEach((color,i)=>g.addColorStop(i/(colors.length-1),color));
    return g;
  };
  // RGB skins sweep a slow rainbow across the board. A custom accent colour
  // replaces the sweep with one steady tint.
  const light=x=>accent||hue((x*1.15+clock*.05)%360);
  const ceramic=grad(254,37,skin.ceramic);
  const key=(x,y,w,type,depth=0)=>{
    const travel=4.1*depth;
    if(skin.rgb){
      ctx.save();
      ctx.shadowColor=light(x);ctx.shadowBlur=7+5*depth;
      box(x,y+2.5,w,14,3.6,light(x));
      ctx.restore();
    }else box(x,y+2.5,w,14,3.6,skin.shadow);
    box(x,y+travel,w,15-travel,3.6,skin.sides[type]);
    if(skin.rgb){
      // Translucent doubleshot caps: the switch LED shows through the skirt.
      ctx.save();ctx.globalAlpha*=.55+.45*depth;box(x,y+travel+6,w,9-travel*.6,3.6,light(x));ctx.restore();
    }
    const paper=type===1?ceramic:skin.caps[type];
    box(x+.4,y+travel,w-.8,10.8,3.3,depth>.45?(skin.rgb?light(x):skin.pressed):paper);
    if(skin.rgb&&depth<=.45){
      const sheen=ctx.createLinearGradient(0,y+travel,0,y+travel+10.8);
      sheen.addColorStop(0,'rgba(255,255,255,0)');sheen.addColorStop(1,light(x).replace(/[\d.]+\)$/,'.32)'));
      box(x+.4,y+travel,w-.8,10.8,3.3,sheen);
    }
    box(x+2,y+travel+.4,w-4,1.9,.9,skin.shine);
    if(w<35)box(x+w*.5-2,y+travel+4.6,4,1.7,.85,skin.rgb?light(x).replace(/[\d.]+\)$/,'.55)'):skin.legend[type]);
  };
  if(!front){
    box(37,262,256,36,10,grad(262,36,skin.shell));
    box(38,253,254,40,10,grad(253,40,skin.top));
    box(43,256,244,33,7,skin.plate);
    if(skin.rgb){
      // Underglow seeps out of the switch plate.
      const g=ctx.createLinearGradient(43,0,287,0);
      for(let i=0;i<=6;i++)g.addColorStop(i/6,accent||hue((i*60+clock*.05)%360,100,60,.55));
      box(43,284,244,5,3,g);
    }
    for(let i=0;i<10;i++)key(49+i*23.4,254,21,i===0?2:i===9?0:1,i===3?press[0]:i===6?press[1]:0);
    for(let i=0;i<10;i++)key(46+i*24,266,21.7,i===0||i===9?0:1,i===3?press[0]:i===6?press[1]:0);
  }else{
    key(45,278,27,0);
    key(75,278,22,1);
    key(100,278,24,0,press[0]);
    key(127,278,76,1);
    key(206,278,24,0,press[1]);
    key(233,278,22,1);
    key(258,278,27,2);
    box(41,293,248,4.9,2.4,grad(293,5,skin.lip));
    if(skin.rgb){
      const g=ctx.createLinearGradient(41,0,289,0);
      for(let i=0;i<=6;i++)g.addColorStop(i/6,accent||hue((i*60+clock*.05)%360,100,64,.9));
      box(44,296.2,242,1.6,.8,g);
    }
    for(let i=0;i<2;i++){
      const v=press[i];
      if(v<=.01)continue;
      const x=i?218:112;
      ctx.save();
      ctx.globalAlpha*=v;
      ctx.shadowColor=skin.rgb?light(x):skin.glow;ctx.shadowBlur=9;
      box(x-10,292,20,3,1.5,skin.rgb?light(x):skin.spark);
      ctx.restore();
    }
  }
  ctx.restore();
}
