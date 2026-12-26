// Prop Renderer. Each prop is a small procedural drawing in head-local
// space (origin at the anchor, +y down, 1 unit = 1 px of Doudou's frontal head
// in the 320 px layer). Procedural vector art keeps the package tiny and stays
// crisp at any zoom, and the shading recipe matches the soft-vinyl figures:
// a warm key light from the upper left, a satin highlight, a cool rim and a
// soft contact shadow where the piece rests on the hood.

const g2=(ctx,x0,y0,x1,y1,stops)=>{
  const g=ctx.createLinearGradient(x0,y0,x1,y1);
  stops.forEach(([o,c])=>g.addColorStop(o,c));return g;
};
const rg=(ctx,x,y,r0,x1,y1,r1,stops)=>{
  const g=ctx.createRadialGradient(x,y,r0,x1,y1,r1);
  stops.forEach(([o,c])=>g.addColorStop(o,c));return g;
};
function ellipse(ctx,x,y,rx,ry,rot=0){ctx.beginPath();ctx.ellipse(x,y,rx,ry,rot,0,Math.PI*2)}
function softShadow(ctx,draw,blur=6,color='rgba(40,20,30,.32)',dx=1.5,dy=3){
  ctx.save();ctx.shadowColor=color;ctx.shadowBlur=blur;ctx.shadowOffsetX=dx;ctx.shadowOffsetY=dy;draw();ctx.restore();
}

// State props. Kero Pals 4.0 has no wardrobe: these pieces only appear as part
// of an animation state (the hard hat while Codex runs a command), never as
// something the user equips.
// Generic satin fill: base gradient + soft top highlight, like the vinyl hood.
function satin(ctx,path,{light,base,mid,dark},x0,y0,x1,y1){
  ctx.fillStyle=g2(ctx,x0,y0,x1,y1,[[0,light],[.35,base],[.78,mid],[1,dark]]);ctx.fill(path);
}
function gloss(ctx,x,y,rx,ry,rot=0,a=.7){ellipse(ctx,x,y,rx,ry,rot);ctx.fillStyle=`rgba(255,255,255,${a})`;ctx.fill()}
function contactShadow(ctx,x,y,rx,ry,a=.3){
  ctx.save();ellipse(ctx,x,y,rx,ry);ctx.fillStyle=rg(ctx,x,y,0,x,y,Math.max(rx,ry),[[0,`rgba(70,35,40,${a})`],[1,'rgba(70,35,40,0)']]);ctx.fill();ctx.restore();
}

const C={
  red:{light:'#ffb3a8',base:'#f0564b',mid:'#c9372f',dark:'#8e221d'},
  navy:{light:'#8fa6d6',base:'#3e5a9a',mid:'#2b4377',dark:'#182746'},
  cream:{light:'#fffdf8',base:'#fbf1e3',mid:'#ead7c1',dark:'#c9ab8e'},
  plum:{light:'#ffc7cf',base:'#e47a8c',mid:'#bf5368',dark:'#83344a'},
  yellow:{light:'#fff6b8',base:'#ffd23c',mid:'#f1ad15',dark:'#b9790c'},
  gold:{light:'#fff4c4',base:'#ffd360',mid:'#e6a830',dark:'#9c6a17'},
  sky:{light:'#e6f7ff',base:'#9fdcff',mid:'#74c3f2',dark:'#3d86c0'}
};

function hardhat(ctx,{tint=C.yellow}={}){
  contactShadow(ctx,0,-66,112,24,.38);
  const dome=new Path2D();
  dome.moveTo(-90,-70);dome.bezierCurveTo(-92,-150,92,-150,90,-70);dome.closePath();
  softShadow(ctx,()=>{ctx.fillStyle=tint.mid;ctx.fill(dome)},6);
  satin(ctx,dome,tint,-50,-140,50,-70);
  // ridge
  const ridge=new Path2D();ridge.moveTo(-9,-70);ridge.bezierCurveTo(-11,-122,-8,-136,0,-137);ridge.bezierCurveTo(8,-136,11,-122,9,-70);ridge.closePath();
  ctx.fillStyle=g2(ctx,-9,0,9,0,[[0,tint.mid],[.5,tint.light],[1,tint.mid]]);ctx.fill(ridge);
  // brim
  const brim=new Path2D();
  brim.moveTo(-112,-70);brim.bezierCurveTo(-112,-78,112,-78,112,-70);brim.bezierCurveTo(112,-56,-112,-56,-112,-70);
  softShadow(ctx,()=>{ctx.fillStyle=tint.dark;ctx.fill(brim)},8,'rgba(40,20,30,.4)',0,5);
  satin(ctx,brim,tint,0,-78,0,-56);
  // studio sticker
  ctx.save();ctx.translate(-46,-100);ctx.rotate(-.18);
  ctx.beginPath();ctx.roundRect(-15,-10,30,20,5);ctx.fillStyle='#1b2232';ctx.fill();
  ctx.fillStyle='#fff';ctx.font='800 11px Inter,Segoe UI,sans-serif';ctx.textAlign='center';ctx.fillText('JK',0,4);
  ctx.fillStyle='#ff4b0a';ctx.fillRect(4,5,9,2.4);ctx.restore();
  gloss(ctx,30,-122,22,8,.4,.55);
}

export const items={
  hardhat:{slot:'headwear',layer:'head',draw:hardhat}
};
const order=['hardhat'];

// Draw a set of equipped items for the current blended anchor.
export function drawAccessories(ctx,anchor,equipped,options={}){
  for(const id of order.filter(i=>equipped.includes(i))){
    const item=items[id];if(!item)continue;
    const a=item.layer==='eyes'?anchor.eyes:item.layer==='neck'?anchor.neck:anchor.head;
    ctx.save();
    ctx.translate(a.x,a.y);ctx.rotate((a.r||0)*Math.PI/180);ctx.scale(a.s||1,a.s||1);
    // Hats sink onto the crown so the fluffy hood rim tucks under the band.
    if(item.slot==='headwear'){ctx.translate(0,a.seat??26);ctx.scale(1.1,1.1)}
    item.draw(ctx,options[id]||{});
    ctx.restore();
  }
}
