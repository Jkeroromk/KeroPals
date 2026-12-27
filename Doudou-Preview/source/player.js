import {createTimeline} from '../../src/engine/timeline.js';
import {drawCue} from '../../src/engine/cues.js';
/* Hand-authored exposure sheet, milliseconds. Each drawing keeps a planted paw
   on the 297/313 contact plane. The actor never scales or drifts between poses. */
import {cachedKeyboard,drawKeyboard,keyboardSkins} from '../../src/engine/keyboard.js';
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
  const timeline=createTimeline();
  const {reel,startAction}=timeline;
  let extra=options.extra||null;
  let cell=atlas.width/12;
  const layer=document.createElement('canvas');
  const cellSize=options.compact?Math.min(320,Math.ceil(320*scale),cell):320;
  layer.width=layer.height=cellSize;
  const g=layer.getContext('2d');
  function stamp(id,weight) {
    g.globalAlpha=weight;
    if(id>=1000){
      // Without the extra atlas the new poses fall back to the straight pose.
      if(!extra)id=timeline.straight;
      else{
        const k=id-1000,c=extra.width/8;
        g.drawImage(extra,(k%8)*c,Math.floor(k/8)*c,c,c,0,0,cellSize,cellSize);
        return;
      }
    }
    g.drawImage(atlas,(id%12)*cell,Math.floor(id/12)*cell,cell,cell,0,0,cellSize,cellSize);
  }
  frame.width=frame.height=canvas.width=canvas.height=Math.round((size+pad*2)*scale);
  display.globalCompositeOperation='copy';
  ctx.scale(scale,scale);
  ctx.translate(pad,pad);
  let prior='',paintedFX=false;
  function contact(x,y,w,h,strength){
    ctx.save();ctx.translate(x,y);ctx.scale(w,h);
    const ink=ctx.createRadialGradient(0,0,0,0,0,1);
    ink.addColorStop(0,'rgba(0,6,15,'+strength+')');
    ink.addColorStop(1,'rgba(0,6,15,0)');
    ctx.fillStyle=ink;ctx.fillRect(-1,-1,2,2);ctx.restore();
  }
  // Keyboard skins and accessories live in their own modules. Geometry and
  // paw-contact timing are unchanged from 3.4.
  const board=options.compact?cachedKeyboard():drawKeyboard;
  const keyboard=(amount,press,front)=>board(ctx,amount,press,front,look.skin,look.clock,look.keyLight);
  function paint(track,ms,clock){
    look.clock=clock??ms;
    const {pose,cues,l,r,q,code,id,last,keys,pressure,feet}=timeline.sample(track,ms);
    const live=look.skin.rgb&&!look.keyLight&&(last.a>=8&&last.a<=11||last.b>=8&&last.b<=11);
    if(code!==prior||paintedFX||cues.length||live||look.dirty){
      look.dirty=false;
      ctx.clearRect(-pad,-pad,size+pad*2,size+pad*2);
      contact(164,299,135,10,.66);
      contact(139,301,43,9,feet[0]);
      contact(206,301,44,9,feet[1]);
      keyboard(keys,pressure,false);
      if(code!==prior){
        g.clearRect(0,0,cellSize,cellSize);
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
      if(look.effects!==false)for(const m of cues)if(m.cue!=='L'&&m.cue!=='R')drawCue(ctx,m.cue,ms-m.at);
      display.drawImage(frame,0,0);
      paintedFX=cues.length>0;
      prior=code;
      if(scene.dataset.pose!==String(id))scene.dataset.pose=id;
    }
    if(scene.dataset.action!==pose.action)scene.dataset.action=pose.action;
    return {id:pose.id,action:pose.action,l,r,q,code,hold:live||cues.length?0:last.hold||0};
  }
  function smooth(on){timeline.smooth(on);prior=-1;}
  function still(id){
    return paint({sheet:[{id,action:'still',start:0,end:100}],marks:[],tail:id},0);
  }
  function setAtlas(next,nextExtra=null){
    atlas=next;cell=next.width/12;extra=nextExtra;prior=-1;
  }
  function dress(next){Object.assign(look,next);look.dirty=true;prior=-1}
  return {reel,paint,startAction,smooth,still,setAtlas,dress,look};
}
