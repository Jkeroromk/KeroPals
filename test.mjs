import assert from 'node:assert/strict'
import {initial,interact} from './src/state.mjs'
const now=new Date(2026,11,25,10)
let s=interact(initial,'wave',now)
assert.equal(s.profiles.doudou.xp,2)
assert.equal(interact(s,'wave',now).action.gain,0)
assert.equal(interact({...s,pet:'fox'},'wave',now).profiles.fox.xp,2)
for(let i=1;i<=20;i++)s=interact(s,'work',new Date(+now+31000*i))
assert.equal(s.profiles.doudou.xp,60)
assert.equal(interact(s,'nap',new Date(2026,11,26)).profiles.doudou.xp,63)
console.log('Growth checks passed')
import {normalize,activityMood} from './src/state.mjs'
assert.equal(normalize({size:208}).size,168)
assert.equal(normalize({size:56}).size,98)
assert.equal(normalize({size:136}).size,136)
assert.equal(activityMood(initial,true,100),'busy')
assert.equal(activityMood({...initial,typing:false},true,120),'idle')
assert.equal(activityMood(initial,false,299999),'idle')
assert.equal(activityMood(initial,false,300000),'asleep')
assert.equal(activityMood({...initial,sleep:0},false,10000000),'idle')
assert.equal(activityMood(initial,false,0),'idle')
assert.equal(activityMood(initial,false,600000,true),'agent')
assert.equal(activityMood(initial,true,600000,true),'busy')
assert.equal(activityMood({...initial,typing:false},false,100,true),'idle')
console.log('Size, work and idle checks passed')

import {applyScene,scenes,calibrate,sceneStatus} from './src/state.mjs'
assert.equal(normalize(null).wall,true)
assert.equal(normalize({scene:'retired'}).scene,'aurora')
assert.equal(normalize({wall:false,scene:'snow'}).wall,false)
assert.equal(Object.keys(scenes).length,6)
for(const id of Object.keys(scenes)){
 const chosen=normalize({wall:false,scene:id,...applyScene(id)})
 assert.equal(chosen.wall,true)
 assert.equal(chosen.scene,id)
}
assert.equal(sceneStatus(false,3),'已关闭，选图即可开启')
assert.equal(sceneStatus(true,0),'等待聊天窗口')
assert.equal(sceneStatus(true,1),'已应用到 ChatGPT')
assert.equal(sceneStatus(true,2),'已应用到 Claude')
assert.equal(sceneStatus(true,3),'已应用到 ChatGPT 和 Claude')
const previous=normalize({profiles:s.profiles,wall:false})
const chat=calibrate(previous.calibration,0,[16,-9])
const both=calibrate(chat,1,[-22,6])
const restored=normalize(JSON.parse(JSON.stringify({...previous,calibration:both})))
assert.deepEqual(restored.calibration,[[16,-9],[-22,6]])
assert.deepEqual(restored.profiles,s.profiles)
assert.equal(restored.wall,false)
assert.deepEqual(calibrate(restored.calibration,0,[0,0]),[[0,0],[-22,6]])
assert.deepEqual(previous.calibration,[[0,0],[0,0]])
assert.deepEqual(normalize({calibration:[[1e5,-200],[NaN,1.6]]}).calibration,[[160,-96],[0,2]])
assert.deepEqual(normalize({calibration:null}).calibration,[[0,0],[0,0]])
assert.equal(normalize({}).tapVolume,1)
assert.equal(normalize({tapVolume:0}).tapVolume,0)
assert.equal(normalize({tapVolume:99}).tapVolume,1)
assert.equal(normalize({typingFx:false}).typingFx,false)
console.log('Scene selection and per-client calibration checks passed')

import {createDoudou} from './Doudou-Preview/source/player.js'
// Simulate a transparent WebView. No clear or partial draw may hit its
// visible canvas, even if the same typing clip loops or gets interrupted.
let presented=0,glows=0
const screen={
 clearRect(){assert.fail('Cleared the live pet')},
 drawImage(frame){
   assert.equal(this.globalCompositeOperation,'copy')
   assert.equal(frame.width,906)
   assert.equal(frame.height,906)
   assert.ok(frame.ctx.actorDrawn)
   presented++
 }
}
function mockCanvas(){
 const ctx=new Proxy({
   clearRect(){this.actorDrawn=false},
   drawImage(){this.actorDrawn=true},
   createLinearGradient(){return {addColorStop(){}}},
   createRadialGradient(...args){if(args[5]===37)glows++;return {addColorStop(){}}}
 },{get:(obj,key)=>obj[key]??(()=>{})})
 return {ctx,getContext:()=>ctx}
}
globalThis.document={createElement:mockCanvas}
try{
 const host={dataset:{},querySelector:()=>({getContext:()=>screen})}
 const actor=createDoudou(host,{width:3840},{scale:2,extra:{width:2560},look:{character:'fox'}})
 let strikes=[]
 actor.dress({typingFx:true,onTap:(right,action)=>strikes.push([right,action])})
 for(const action of ['look','busy','busy','agent','busy','rest']){
   strikes=[]
   const track=actor.startAction(action)
   for(let t=0;t<track.duration;t+=33){
     actor.paint(track,t,t)
     assert.ok(presented>0)
   }
   const hits=track.marks.filter(m=>m.cue==='L'||m.cue==='R').map(m=>[m.cue==='R',action])
   assert.deepEqual(strikes,hits)
 }
 assert.ok(glows>0)
 const lit=glows
 actor.dress({typingFx:false})
 const mutedLights=actor.startAction('busy')
 for(let t=0;t<mutedLights.duration;t+=33)actor.paint(mutedLights,t,t)
 assert.equal(glows,lit)
 console.log('Matched left and right taps without duplicate cues, verified glow toggle')
 assert.ok(presented>100)
 console.log('Actor frame checks passed',presented)
}finally{delete globalThis.document}
