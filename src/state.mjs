export const pals={doudou:'豆豆',frog:'青柠',fox:'小橘',panda:'团子'}
export const initial={pet:'doudou',size:208,show:true,locked:true,scene:'sakura',wall:false,auto:true,profiles:{},action:null}
export function interact(s,type,now=new Date()){
 const id=s.pet,p=s.profiles[id]||{},day=now.toDateString()
 const used=p.day===day?p.used:0
 const remaining=Math.max(0,Math.ceil(((p.last?.[type]||0)+30000-now.getTime())/1000))
 const gain=remaining?0:Math.min(60-used,{wave:2,work:4,nap:3}[type])
 const profile={xp:(p.xp||0)+gain,day,used:used+gain,last:{...p.last,...(gain?{[type]:now.getTime()}:{})}}
 return {...s,profiles:{...s.profiles,[id]:profile},action:{id,type,time:now.getTime(),gain,remaining}}
}
