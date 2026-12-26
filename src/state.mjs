export const pals={doudou:'豆豆',frog:'青柠',fox:'小橘',panda:'团子'}
export const initial={pet:'doudou',size:136,dock:2,typing:true,sleep:5,show:true,locked:true,scene:'aurora',wall:false,auto:true,profiles:{},action:null}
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
 return s
}
export function activityMood(s,working,idle,generating=false){
 if(working&&s.typing)return 'busy'
 if(generating&&s.typing)return 'agent'
 return s.sleep>0&&idle>=s.sleep*60000?'asleep':'idle'
}
