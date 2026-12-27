// The native layer only sends geometry relative to the current chat editor.
// Each burst stays at the position where that edit occurred.
export function attachCaretEffects(canvas){
 const ctx=canvas.getContext('2d')
 let events=[],frame=0,sequence=0
 const star=(x,y,r,angle,tint)=>{
   ctx.save()
   ctx.translate(x,y)
   ctx.rotate(angle)
   ctx.fillStyle=tint
   ctx.shadowColor=tint
   ctx.shadowBlur=5
   ctx.beginPath()
   ctx.moveTo(0,-r)
   for(let k=0;k<4;k++){
     ctx.quadraticCurveTo(.19*r,-.19*r,r,0)
     ctx.rotate(Math.PI/2)
   }
   ctx.fill()
   ctx.restore()
 }
 function draw(now){
   frame=0
   const w=canvas.clientWidth,h=canvas.clientHeight,dpr=Math.min(devicePixelRatio,3)
   if(canvas.width!==Math.round(w*dpr)||canvas.height!==Math.round(h*dpr)){
     canvas.width=Math.round(w*dpr)
     canvas.height=Math.round(h*dpr)
   }
   ctx.setTransform(dpr,0,0,dpr,0,0)
   ctx.clearRect(0,0,w,h)
   events=events.filter(e=>now-e.time<440)
   for(const e of events){
     const t=Math.max(0,(now-e.time)/440),x=w*e.x,y=h*e.y
     const tint=e.side>0?'#9aeaff':'#ffd793'
     ctx.save()
     if(t<.55){
       const r=7+15*t
       const light=ctx.createRadialGradient(x,y,0,x,y,r)
       light.addColorStop(0,'#fffdea')
       light.addColorStop(.45,tint)
       light.addColorStop(1,tint+'00')
       ctx.globalAlpha=.42*(1-t/.55)**2
       ctx.fillStyle=light
       ctx.fillRect(x-r,y-r,r*2,r*2)
     }
     for(let i=0;i<3;i++){
       const p=Math.max(0,(t-i*.08)/(1-i*.08)),rise=1-(1-p)**2
       ctx.globalAlpha=Math.sin(Math.PI*p)**.7
       star(x+e.side*(i===1?-1:1)*(3+rise*(i===2?21:11)),
         y-5-rise*(i===1?21:i===2?15:33),[4.4,3.1,2.3][i]*Math.sin(p*Math.PI)**.55,
         (p-.5)*e.side*.85,i===1?'#e0b6ff':tint)
     }
     ctx.restore()
   }
   if(events.length)frame=requestAnimationFrame(draw)
 }
 window.keroCaret=(x,y)=>{
   if(x==null||y==null){
     if(frame)cancelAnimationFrame(frame)
     events=[]
   }
   else if(x>=0&&x<=1&&y>=0&&y<=1){
     events.push({x,y,side:++sequence%2?1:-1,time:performance.now()})
     if(events.length>12)events.shift()
     // Keep the first flash immediate and batch subsequent edits at vsync.
     if(frame)return
   }
   draw(performance.now())
 }
}
