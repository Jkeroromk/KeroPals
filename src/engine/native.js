import {createTimeline} from './timeline.js'

// No animation clock or per-frame IPC in WebView2. Send an entrance and one
// seamless loop on each change of state. The native compositor clocks the loop.
const cell=id=>id<1000?id:132+id-1000
const byte=x=>Math.round(Math.max(0,Math.min(x,1))*255)
const step=1000/60
function encode({l,r,q,keys,pressure,feet,cues},ms){
 const [left,right]=pressure.map(p=>Math.round(p*12))
 const board=right?12+right:left
 const fx=cues.find(m=>m.cue==='sleep'||m.cue==='gleam')
 const sprite=fx?(fx.cue==='sleep'?1:58)+Math.floor((ms-fx.at)*.03):0
 return [cell(l),cell(r),byte(q),byte(keys),board,sprite,...feet.map(byte)]
}

export function createDirector(){
 const motion=createTimeline()
 let current
 return (mood,action,now=performance.now())=>{
  if(current){
   const {start,states,loopAt}=current
   const i=Math.max(0,Math.floor((now-start)/step))
   motion.resume(states[i<states.length?i:loopAt+(i-loopAt)%(states.length-loopAt)])
  }
  const frames=[],states=[]
  function add(name){
   const track=motion.startAction(name)
   for(let i=0;i*step<track.duration;i++){
    const ms=i*step
    const state=motion.sample(track,ms)
    states.push(state.last)
    frames.push(encode(state,ms))
   }
   motion.resume({a:track.tail,b:track.tail,p:0})
  }
  if(action)add(action)
  if(mood==='idle')add('look')
  else if(mood==='asleep')add('drowsy')
  else add(mood)
  const loopAt=frames.length
  if(mood==='idle'){add('rest');add('look')}
  else add(mood)
  current={start:now,loopAt,states}
  return {loopAt,frames}
 }
}

// Rasterize the small localized feedback label only on an actual interaction.
// Its backing store travels once, independently of the 60 Hz character loop.
export function feedback(text,size){
 const canvas=document.createElement('canvas')
 const ratio=Math.min(3,window.devicePixelRatio||1)
 canvas.width=Math.round(size*ratio)
 canvas.height=Math.ceil(22*ratio)
 const g=canvas.getContext('2d')
 g.scale(ratio,ratio)
 const font=Math.min(13,Math.max(10,size*.073))
 g.font='bold '+font+'px "Microsoft YaHei UI",sans-serif'
 g.textBaseline='middle'
 g.textAlign='center'
 g.fillStyle='#fffaf4f2'
 const width=Math.min(size-2,Math.ceil(g.measureText(text).width)+12)
 g.beginPath()
 g.roundRect((size-width)*.5,1,width,20,9)
 g.fill()
 g.fillStyle='#ca425f'
 g.fillText(text,size*.5,11,width-8)
 return {width:canvas.width,rgba:Array.from(g.getImageData(0,0,canvas.width,canvas.height).data)}
}
