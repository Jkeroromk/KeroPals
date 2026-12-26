import {createSceneMotion} from './scenes-motion'
import React,{useEffect,useState,useRef} from 'react'
import {createRoot} from 'react-dom/client'
import {isTauri,invoke} from '@tauri-apps/api/core'
import {getCurrentWindow,LogicalSize} from '@tauri-apps/api/window'
import {check} from '@tauri-apps/plugin-updater'
import {relaunch} from '@tauri-apps/plugin-process'
import {createDoudou} from '../Doudou-Preview/source/player'
import {initial,pals,interact,normalize,activityMood} from './state.mjs'
import './style.css'
import {version} from '../package.json'

const native=isTauri(), win=native&&getCurrentWindow(), mode=win?.label==='wall-claude'?'wall':win?.label||'main'
document.documentElement.dataset.surface=mode
const key='keropals.v5'
function read(){
 try{return normalize(JSON.parse(localStorage.getItem(key)))}catch{return initial}
}
function load(src){
 const img=new Image()
 img.src='/'+src+'.webp'
 return img.decode().then(()=>img)
}
const scenes={sakura:'樱花',rain:'雨夜',stars:'星空',snow:'初雪',forest:'森林',aurora:'极光'}
const paths={
 paw:'M9 11Q12 8 15 11L20 17Q21 22 16 21Q12 19 8 21Q3 22 4 17Z M3 8a1.35 1.9 0 1 0 .1 0 M9 3a1.4 2.2 0 1 0 .1 0 M15 3a1.4 2.2 0 1 0 .1 0 M21 8a1.35 1.9 0 1 0 .1 0',
 heart:'M12 21L3 12C-2 4 8 0 12 7C16 0 26 4 21 12Z',
 gear:'M3 7H21M3 17H21M8 4V10M16 14V20',
 image:'M5 3H19Q21 3 21 5V19Q21 21 19 21H5Q3 21 3 19V5Q3 3 5 3ZM3 17L9 11L14 16L17 13L21 17M16 8h.1',
 pin:'M6 3H18L16 6V11L20 15H4L8 11V6ZM12 15V22',
 wave:'M7 13L3 7Q3 4 5 5L10 11L5 4Q5 1 7 2L13 9L10 3Q10 0 12 2L18 10L18 7Q20 4 21 8L21 14Q20 23 11 21L3 15Q1 12 4 12L7 14M17 2L20 4M2 19L6 22',
 keyboard:'M2 5H22V19H2ZM6 9H6.1M10 9H10.1M14 9H14.1M18 9H18.1M6 12H6.1M10 12H10.1M14 12H14.1M18 12H18.1M8 16H16',
 moon:'M20 15A9 9 0 0 1 9 4A9 9 0 1 0 20 15ZM18 2V8M15 5H21',
 check:'M4 13L10 18L20 6',up:'M12 19V5M5 12L12 5L19 12',plus:'M12 4V20M4 12H20',
 mic:'M9 5a3 3 0 0 1 6 0V11a3 3 0 0 1-6 0ZM5 10A7 7 0 0 0 19 10M12 17V22',
 shield:'M12 2L4 5V11Q4 18 12 22Q20 18 20 11V5ZM8 12L11 15L16 9',
 minimize:'M4 17H20',
 power:'M12 2V12M6 5A9 9 0 1 0 18 5'}
function Icon({name}){
 return <svg aria-hidden="true" viewBox="0 0 24 24" fill={['paw','heart'].includes(name)?'currentColor':'none'} stroke="currentColor" strokeWidth="1.8" strokeLinecap="round" strokeLinejoin="round"><path d={paths[name]}/></svg>
}
function Actor({pet,action,still=false,mood='idle'}){
 const ref=useRef(),current=useRef()
 current.current={action,mood}
 useEffect(()=>{
  let stopped=false,timer
  Promise.all([load(pet),load(pet+'-extra')]).then(([atlas,extra])=>{
   if(stopped)return
   const player=createDoudou(ref.current,atlas,{extra,scale:still?1:2,look:{character:pet}})
   if(still){player.still(3);return}
   player.smooth(true)
   let track,last,start=0,count=0,prior=''
   function tick(){
    const now=performance.now(),{action:a,mood:state}=current.current
    const trigger=a?.id===pet&&a.time!==last&&Date.now()-a.time<2200
    if(trigger||state!==prior||!track||now-start>=track.duration){
     last=a?.time
     track=player.startAction(trigger?a.type:['busy','agent'].includes(state)?state:state==='asleep'?(prior==='asleep'?'asleep':'drowsy'):['look','rest'][count++%2]);prior=state
     start=now
    }
    player.paint(track,now-start,now)
    timer=setTimeout(tick,mode==='wall'?50:33)
   }
   tick()
  }).catch(()=>{if(ref.current)ref.current.innerText='角色加载失败'})
  return ()=>{stopped=true;clearTimeout(timer)}
 },[pet,still])
 return <span className="actor" ref={ref}><canvas/></span>
}
function Landscape({s}){
 const ref=useRef()
 useEffect(()=>{
  const canvas=ref.current, motion=createSceneMotion(canvas)
  function draw(){
   const {clientWidth:w,clientHeight:h}=canvas
   const ratio=Math.min(devicePixelRatio,2)
   if(canvas.width!==Math.round(w*ratio)||canvas.height!==Math.round(h*ratio)){
    canvas.width=Math.round(w*ratio);canvas.height=Math.round(h*ratio)
    canvas.getContext('2d').scale(ratio,ratio)
   }
   motion.draw(performance.now(),w,h,s.scene,1,'idle')
  }
  draw()
  const interval=setInterval(draw,50)
  return ()=>clearInterval(interval)
 },[s.scene])
 return <div className={mode==="wall"?"land chat":"land"} style={{backgroundImage:'url(/scn-'+s.scene+'.webp)'}}><canvas ref={ref}/></div>
}
function Toggle({label,on,click}){
 return <button className="toggle" role="switch" aria-checked={on} onClick={click}>{label}<i/></button>
}
function App(){
 const [s,set]=useState(read),[notice,say]=useState(''),[status,report]=useState(''),[busy,wait]=useState(false),[update,offer]=useState(null)
 const pointer=useRef(null)
 const [tab,select]=useState('伙伴')
 useEffect(()=>{
   function esc(e){if(e.key==='Escape'){setPrefs(false);select('伙伴')}}
   window.addEventListener('keydown',esc)
   return ()=>window.removeEventListener('keydown',esc)
 },[])
 const [prefs,setPrefs]=useState(false),[mood,changeMood]=useState('idle')
 useEffect(()=>{
   if(!native||mode==='wall')return
   let cancelled=false,task
   async function poll(){
     try{
       const [working,idle,generating]=await invoke('activity')
       if(!cancelled)changeMood(activityMood(s,working,idle,generating))
     }finally{if(!cancelled) task=setTimeout(poll,220)}
   }
   poll()
   return ()=>{cancelled=true;clearTimeout(task)}
 },[s.typing,s.sleep])
 function save(next){
  localStorage.setItem(key,JSON.stringify(next));set(next)
 }
 const patch=changes=>save({...read(),...changes})
 function play(type){save(interact(read(),type))}
 useEffect(()=>{
  const sync=e=>{if(e.key===key)set(read())}
  window.addEventListener('storage',sync)
  return ()=>window.removeEventListener('storage',sync)
 },[])
 useEffect(()=>{
  if(mode==='pal')win.setSize(new LogicalSize(s.size,s.size))
 },[s.size])
 useEffect(()=>{
  if(native&&mode==='main')invoke('configure',{visible:s.show,locked:s.locked,effect:s.wall,dock:s.dock}).catch(e=>say(String(e)))
 },[s.show,s.locked,s.wall,s.dock])
 useEffect(()=>{
  const a=s.action
  if(!a||a.id!==s.pet||Date.now()-a.time>2000)return
  say(a.gain?'好感度 +'+a.gain:a.remaining?a.remaining+' 秒后可再获得好感':'今日好感已满')
  const timer=setTimeout(()=>say(''),2100)
  return ()=>clearTimeout(timer)
 },[s.action,s.pet])
 async function upgrade(install=false){
  if(!native){report('请在桌面版中检查更新');return}
  wait(true)
  try{
   if(install){report('正在下载并验证签名…');await update.downloadAndInstall();await relaunch();return}
   report('检查中…')
   const u=await check({timeout:15000})
   offer(u);report(u?'发现新版 '+u.version:'已是最新版本')
  }catch{report('更新暂不可用，请稍后重试')}finally{wait(false)}
 }
 useEffect(()=>{
  if(!native||mode!=='main'||!s.auto)return
  upgrade()
  const timer=setInterval(()=>upgrade(),86400000)
  return ()=>clearInterval(timer)
 },[s.auto])
 if(mode==='wall')return <Landscape s={s}/>
 if(mode==='pal')return <button className="floating" title="点击挥手 · 右键设置"
 onContextMenu={e=>{e.preventDefault();invoke('center')}}
 onPointerDown={e=>{if(e.button===0){pointer.current=[e.screenX,e.screenY];e.currentTarget.setPointerCapture(e.pointerId)}}}
 onPointerMove={e=>{const p=pointer.current;if(!s.locked&&p&&e.buttons===1&&Math.hypot(p[0]-e.screenX,p[1]-e.screenY)>5){pointer.current=null;win.startDragging()}}}
 onPointerUp={e=>{if(pointer.current&&e.button===0)play('wave');pointer.current=null}}
 onPointerCancel={()=>pointer.current=null}><Actor pet={s.pet} action={s.action} mood={mood}/>{notice&&<strong>{s.action?.remaining ? s.action.remaining+' 秒后可加分' : notice}</strong>}</button>
 const xp=s.profiles[s.pet]?.xp||0,lv=Math.min(50,1+Math.floor(xp/100))
 const species={doudou:'比熊犬',frog:'小青蛙',fox:'小狐狸',panda:'大熊猫'}
 return <main data-tab={tab}>
 <nav aria-label="设置中心">{Object.entries({'伙伴':'heart','场景':'image','停靠':'pin','互动':'keyboard','设置':'gear'}).map(([name,icon])=><button key={name} aria-pressed={prefs?name==='设置':tab===name} onClick={()=>name==='设置'?setPrefs(true):select(name)}><Icon name={icon}/>{name}</button>)}</nav>
 <header><div className="word"><span className="mark"><Icon name="paw"/></span>Kero Pals</div>
 <div className="tools"><Toggle label="显示伙伴" on={s.show} click={()=>patch({show:!s.show})}/><span className="version">v{version}</span><button className="gear" onClick={()=>setPrefs(true)}><Icon name="gear"/>偏好设置</button></div></header>
 <div className="grid">
 <section>
 <div className="stage"><Landscape s={s}/>{tab==="互动"&&<div className="daily">今日好感 +{s.profiles[s.pet]?.day===new Date().toDateString()?s.profiles[s.pet].used:0} / 60</div>}
 <div className="info"><span className="badge"><i/>{mood==='agent'?'思考中':mood==='busy'?'工作中':mood==='asleep'?'休息中':'陪伴中'}</span>
 <h1>{pals[s.pet]}<sup>Lv. {lv}</sup></h1>
 <div className="love"><Icon name="heart"/><progress max="100" value={lv===50?100:xp%100}/>{lv===50?'满级':xp%100+' / 100'}</div></div>
 <div className="dockpreview"><button aria-label="与伙伴挥手" className="hero" style={{'--align':s.dock/2,'--width':s.size*1.34+'px'}} onClick={()=>play('wave')}><Actor pet={s.pet} action={s.action} mood={mood}/></button>
 {tab==="停靠"&&<div className="prompt"><Icon name="plus"/><span>今天想聊点什么？</span><Icon name="mic"/><b><Icon name="up"/></b></div>}</div>
 {notice&&<strong>{notice}</strong>}
 <div className="actions">{Object.entries({wave:['挥挥手','wave'],work:['陪我工作','keyboard'],nap:['打个盹','moon']}).map(([id,[name,icon]])=><button key={id} onClick={()=>play(id)}><Icon name={icon}/>{name}</button>)}</div></div>
 <div className="sceneblock">
 <div className="row"><h3><Icon name="image"/>聊天背景</h3><Toggle label="动态背景" on={s.wall} click={()=>patch({wall:!s.wall})}/></div>
 <div className="scenes">{Object.entries(scenes).map(([id,name])=><button key={id} aria-pressed={s.scene===id} onClick={()=>patch({scene:id})}><span style={{backgroundImage:'url(/scn-'+id+'.webp)'}}>{s.scene===id&&<i><Icon name="check"/></i>}</span><em>{name}</em></button>)}</div>
 </div>
 </section>
 <aside>

 <div className="collection"><Icon name="paw"/>伙伴图鉴</div><div className="choices">{Object.entries(pals).map(([id,name])=><button key={id} aria-label={name} aria-pressed={id===s.pet} onClick={()=>{select('伙伴');patch({pet:id,action:null})}}><Actor pet={id} still/><div>{name}<small>{species[id]}</small></div>{id===s.pet&&<i><Icon name="check"/></i>}</button>)}</div>
 <div className="row"><h3><Icon name="pin"/>输入框停靠</h3><Toggle label="锁定" on={s.locked} click={()=>patch({locked:!s.locked})}/></div>
 <div className="positions">{['左侧','居中','右侧'].map((name,i)=><button key={name} aria-pressed={s.locked&&i===s.dock} onClick={()=>{select('停靠');patch({dock:i,locked:true})}}><span className={'dockicon d'+i}/>{name}</button>)}</div>
 <p>{s.locked?'跟随 ChatGPT 和 Claude 的聊天输入框':'自由拖动伙伴，选择停靠位置即可重新锁定'}</p>
 <div className="row measure">伙伴大小<output>{s.size} px</output></div>
 <input aria-label="伙伴大小" type="range" min="98" max="168" step="1" style={{'--fill':(s.size-98)/70*100+'%'}} value={s.size} onChange={e=>{select('停靠');patch({size:+e.target.value})}}/>
 <div className="row limits"><span>98 px</span><span>168 px</span></div>
 <hr/>
 <Toggle label="输入和 AI 回复时陪我工作" on={s.typing} click={()=>patch({typing:!s.typing})}/>
 <div className="row sleepy">无操作后打盹<select aria-label="无操作后打盹" value={s.sleep} onChange={e=>patch({sleep:+e.target.value})}>{[5,10,15,30,0].map(m=><option key={m} value={m}>{m?m+' 分钟':'永不'}</option>)}</select></div>
 <hr/></aside>
 </div>
 <footer><span><Icon name="shield"/>数据保存在本机</span>
 <span className="window-actions">
 <button onClick={()=>native&&win.minimize()} title="点击系统托盘中的 Kero Pals 图标恢复设置中心"><Icon name="minimize"/>最小化到托盘</button>
 <button onClick={()=>native&&invoke('quit')} title="同时关闭伙伴和壁纸"><Icon name="power"/>退出 Kero Pals</button>
 </span></footer>
 {prefs&&<div className="shade" onClick={()=>setPrefs(false)}><article role="dialog" aria-label="偏好设置" onClick={e=>e.stopPropagation()}>
 <div className="row"><h3>偏好设置</h3><button aria-label="关闭" onClick={()=>setPrefs(false)}>✕</button></div>
 <hr/><Toggle label="自动检查更新" on={s.auto} click={()=>patch({auto:!s.auto})}/>
 <div className="row sleepy"><p>{status||'当前版本 '+version}</p><button className="gear" disabled={busy} onClick={()=>upgrade(!!update)}>{update?'安装并重启':'检查更新'}</button></div>
 <hr/><h4>互动与成长</h4><p>挥手、工作和打盹分别增加 2、4、3 点好感。每项互动冷却 30 秒，每只伙伴每天最多获得 60 点。</p>
 <h4>输入与隐私</h4><p>只使用输入框的位置、编辑变更通知和系统空闲时长。不会读取对话内容或记录按键。</p></article></div>}
 </main>
}
createRoot(document.getElementById('root')).render(<App/>)
