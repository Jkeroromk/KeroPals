export const pals={doudou:'豆豆',frog:'青柠',fox:'小橘',panda:'团子'}
export const scenes={sakura:'樱花',rain:'雨夜',stars:'星空',snow:'初雪',forest:'森林',aurora:'极光'}
// One pair of logical offsets per local desktop client. Match the tracker order.
export const clients=['ChatGPT','Claude']
export const limits=[160,96]
export const initial={pet:'doudou',size:136,dock:2,typing:true,typingFx:true,tapVolume:1,sleep:5,show:true,locked:true,scene:'aurora',wall:true,calibration:[[0,0],[0,0]],auto:true,profiles:{},action:null}
export function interact(s,type,now=new Date()){
 const id=s.pet,p=s.profiles[id]||{},day=now.toDateString()
 const used=p.day===day?p.used:0
 const remaining=Math.max(0,Math.ceil(((p.last?.[type]||0)+30000-now.getTime())/1000))
 const gain=remaining?0:Math.min(60-used,{wave:2,work:4,nap:3}[type])
 const profile={xp:(p.xp||0)+gain,day,used:used+gain,last:{...p.last,...(gain?{[type]:now.getTime()}:{})}}
 return {...s,profiles:{...s.profiles,[id]:profile},action:{id,type,time:now.getTime(),gain,remaining}}
}

export function normalize(raw){
 const s={...initial,...raw}
 s.size=Math.max(98,Math.min(168,Math.round(Number(s.size)||136)))
 if(![0,1,2].includes(s.dock))s.dock=2
 if(typeof s.scene!=='string'||!Object.hasOwn(scenes,s.scene))s.scene=initial.scene
 if(typeof s.wall!=='boolean')s.wall=initial.wall
 if(typeof s.typingFx!=='boolean')s.typingFx=initial.typingFx
 if(![0,1,2,3].includes(s.tapVolume))s.tapVolume=initial.tapVolume
 s.calibration=clients.map((_,i)=>limits.map((limit,axis)=>{
   const offset=s.calibration?.[i]?.[axis]
   return Number.isFinite(offset)?Math.max(-limit,Math.min(limit,Math.round(offset))):0
 }))
 return s
}
export function applyScene(scene){
 return {scene:Object.hasOwn(scenes,scene)?scene:initial.scene,wall:true}
}
export function calibrate(calibration,index,pair){
 return calibration.map((old,i)=>i===index?pair:old)
}
export function sceneStatus(on,mask){
 if(!on)return '已关闭，选图即可开启'
 const shown=clients.filter((_,i)=>mask&(1<<i))
 return shown.length?'已应用到 '+shown.join(' 和 '):'等待聊天窗口'
}
export function activityMood(s,working,idle,generating=false){
 if(working&&s.typing)return 'busy'
 if(generating&&s.typing)return 'agent'
 return s.sleep>0&&idle>=s.sleep*60000?'asleep':'idle'
}
