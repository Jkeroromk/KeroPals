// Both the settings preview and the desktop effect atlas use these drawings.
export function drawCue(ctx,cue,age){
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
  effects(cue,age);
}
