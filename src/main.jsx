import {createSceneMotion} from './scenes-motion'
import React,{useEffect,useState,useRef} from 'react'
import {createRoot} from 'react-dom/client'
import {isTauri,invoke} from '@tauri-apps/api/core'
import {getCurrentWindow} from '@tauri-apps/api/window'
import {createDirector,feedback} from './engine/native'
import {check} from '@tauri-apps/plugin-updater'
import {relaunch} from '@tauri-apps/plugin-process'
import {createDoudou} from '../Doudou-Preview/source/player'
import {initial,pals,interact,normalize,activityMood,scenes,clients,limits,applyScene,calibrate,sceneStatus} from './state.mjs'
import './style.css'
import {version} from '../package.json'

const native=isTauri(), win=native&&getCurrentWindow()
document.documentElement.dataset.surface='main'
const key='keropals.v5'
function read(){
 try{return normalize(JSON.parse(localStorage.getItem(key)))}catch{return initial}
}
function load(src){
 const img=new Image()
 img.src='/'+src+'.webp'
 return img.decode().then(()=>img)
}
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
// A hidden native WebView need not be marked hidden by Chromium.
function whenVisible(run){
 let stop
 function sync(){
  if(document.hidden||window.__keroHidden){
   stop?.();stop=null
  }else if(!stop)stop=run()
 }
 document.addEventListener('visibilitychange',sync)
 window.addEventListener('kero-visibility',sync)
 sync()
 return ()=>{
  document.removeEventListener('visibilitychange',sync)
  window.removeEventListener('kero-visibility',sync)
  stop?.()
 }
}
// Keep quick tray toggles warm. Release the preview's canvases and atlas
// references after a longer hide without stopping storage or update listeners.
function usePreviewMounted(){
 const [mounted,setMounted]=useState(true)
 useEffect(()=>{
  let timer
  const hide=()=>{timer=setTimeout(()=>setMounted(false),3000)}
  hide()
  const dispose=whenVisible(()=>{
   clearTimeout(timer)
   setMounted(true)
   return hide
  })
  return ()=>{dispose();clearTimeout(timer)}
 },[])
 return mounted
}
function Actor({pet,action,mood='idle'}){
 const ref=useRef(),current=useRef(),wake=useRef()
 current.current={action,mood}
 useEffect(()=>{wake.current?.()},[action?.time,mood])
 useEffect(()=>{
  let stopped=false,frame,timer,unsubscribe
  Promise.all([load(pet),load(pet+'-extra')]).then(([atlas,extra])=>{
   if(stopped)return
   const scale=Math.min(1,Math.ceil(226*devicePixelRatio*1.5)/453)
   const player=createDoudou(ref.current,atlas,{extra,scale,compact:true,look:{character:pet}})
   player.smooth(true)
   let track,last,start=0,count=0,prior=''
   let next=0
   function tick(now){
    if(stopped)return
    if(now+1<next){frame=requestAnimationFrame(tick);return}
    const {action:a,mood:state}=current.current
    const trigger=a?.id===pet&&a.time!==last&&Date.now()-a.time<2200
    if(trigger||state!==prior||!track||now-start>=track.duration){
     last=a?.time
     track=player.startAction(trigger?a.type:['busy','agent'].includes(state)?state:state==='asleep'?(prior==='asleep'?'asleep':'drowsy'):['look','rest'][count++%2]);prior=state
     start=now
    }
    const step=1000/30
    next=next && now-next<step?next+step:now+step
    const {hold}=player.paint(track,now-start,now)
    // Sleep through a held drawing. Typing, clicks and agent state changes
    // interrupt the timeout immediately, including a long resting pose.
    if(hold>step*2){
     timer=setTimeout(wake.current,hold-step)
    }else frame=requestAnimationFrame(tick)
   }
   unsubscribe=whenVisible(()=>{
    const stop=()=>{clearTimeout(timer);cancelAnimationFrame(frame)}
    wake.current=()=>{
     stop()
     next=0
     frame=requestAnimationFrame(tick)
    }
    wake.current()
    return ()=>{wake.current=null;stop()}
   })
  }).catch(()=>{if(ref.current)ref.current.innerText='角色加载失败'})
  return ()=>{stopped=true;unsubscribe?.();cancelAnimationFrame(frame)}
 },[pet])
 return <span className="actor" ref={ref}><canvas/></span>
}
// Chat overlays run in Rust. Only the settings preview uses a canvas here.
function Landscape({s}){
 const ref=useRef()
 useEffect(()=>{
  const canvas=ref.current
  const motion=createSceneMotion(canvas)
  return whenVisible(()=>{
   let frame,next=0,w,h
   function size(){
    w=canvas.clientWidth;h=canvas.clientHeight
    if(!w||!h)return
    const ratio=Math.min(devicePixelRatio,2)
    canvas.width=Math.round(w*ratio)
    canvas.height=Math.round(h*ratio)
    canvas.getContext('2d').setTransform(canvas.width/w,0,0,canvas.height/h,0,0)
    next=0
   }
   const observer=new ResizeObserver(size)
   observer.observe(canvas)
   size()
   function draw(now){
    frame=requestAnimationFrame(draw)
    if(!w||!h||now+1<next)return
    const step=1000/(s.scene==='rain'?30:20)
    next=next && now-next<step?next+step:now+step
    motion.draw(now,w,h,s.scene,1,'idle')
   }
   frame=requestAnimationFrame(draw)
   return ()=>{observer.disconnect();cancelAnimationFrame(frame)}
  })
 },[s.scene])
 return <div className="land" style={{backgroundImage:'url(/scn-'+s.scene+'.webp)'}}><canvas ref={ref}/></div>
}
function Toggle({label,on,click}){
 return <button className="toggle" role="switch" aria-checked={on} onClick={click}>{label}<i/></button>
}
function Calibration({s,index,choose,patch,available}){
 const pair=s.calibration[index]
 const update=next=>patch({calibration:calibrate(s.calibration,index,next)})
 const hint=!s.show?'打开「显示伙伴」后可在聊天窗口查看'
   :!s.locked?'打开「锁定」后校准生效'
   :native&&!(available&(1<<index))?clients[index]+' 窗口未显示 · 当前仅预览'
   :'本机自动保存 · 正值向右、向下'
 return <div className="calibration">
  <div className="row"><h3><Icon name="pin"/>位置校准</h3>
   <button className="reset" onClick={()=>update([0,0])} aria-label={'重置 '+clients[index]+' 的位置'}>重置位置</button>
  </div>
  <div className="targets" role="group" aria-label="校准应用">
   {clients.map((client,i)=><button key={client} aria-pressed={index===i} onClick={()=>choose(i)}>{client}</button>)}
  </div>
  {['水平','垂直'].map((name,axis)=>{
   const n=pair[axis],max=limits[axis]
   const move=value=>update(pair.map((old,i)=>i===axis?value:old))
   return <div className="axis" key={name}>
    <span>{name}</span>
    <button aria-label={axis?'上移 1 像素':'左移 1 像素'} disabled={n===-max} onClick={()=>move(n-1)}>−</button>
    <input aria-label={name+'偏移'} type="range" min={-max} max={max} step="1" value={n}
     style={{'--fill':(n/max+1)*50+'%'}} onChange={e=>move(Number(e.target.value))}/>
    <button aria-label={axis?'下移 1 像素':'右移 1 像素'} disabled={n===max} onClick={()=>move(n+1)}>+</button>
    <output>{n>0?'+':''}{n} px</output>
   </div>
  })}
  <p>{hint}</p>
 </div>
}
function App(){
 const [s,set]=useState(read),[notice,say]=useState(''),[status,report]=useState(''),[busy,wait]=useState(false),[update,offer]=useState(null)
 const director=useRef(),acted=useRef()
 const [tab,select]=useState('伙伴')
 const [client,choose]=useState(0),[walls,setWalls]=useState(0)
 const [available,setAvailable]=useState(0),[preferred,setPreferred]=useState(0)
 useEffect(()=>{if(tab!=='停靠')choose(preferred)},[preferred,tab])
 const preview=tab==='停靠'?client:null
 const [dx,dy]=s.calibration[client]
 useEffect(()=>{
   function esc(e){if(e.key==='Escape'){setPrefs(false);select('伙伴')}}
   window.addEventListener('keydown',esc)
   return ()=>window.removeEventListener('keydown',esc)
 },[])
 const [prefs,setPrefs]=useState(false),[mood,changeMood]=useState('idle')
 useEffect(()=>{
   if(!native)return
   // The native player needs mood changes even while the preview is hidden.
   let initial=true
   const apply=([working,idle,generating,mask,open,recent])=>{
    changeMood(activityMood(s,working,idle,generating))
    setWalls(mask)
    setAvailable(open)
    setPreferred(recent)
   }
   const update=e=>{initial=false;apply(e.detail)}
   window.addEventListener('kero-activity',update)
   invoke('activity').then(sample=>{if(initial)apply(sample)})
   return ()=>{initial=false;window.removeEventListener('kero-activity',update)}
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
  if(!native)return
  const wave=()=>play('wave')
  window.addEventListener('kero-wave',wave)
  return ()=>window.removeEventListener('kero-wave',wave)
 },[])
 useEffect(()=>{
  if(!native)return
  invoke('configure',{pet:s.pet,size:s.size,visible:s.show,locked:s.locked,effect:s.wall,scene:s.scene,sleep:s.sleep,dock:s.dock,calibration:s.calibration,preview,typingFx:s.typingFx,tapVolume:s.tapVolume}).catch(e=>say(String(e)))
 },[s.pet,s.size,s.show,s.locked,s.wall,s.scene,s.sleep,s.dock,s.calibration,preview,s.typingFx,s.tapVolume])
 useEffect(()=>{
  if(!native||!s.show)return
  director.current??=createDirector()
  const a=s.action
  const action=a?.id===s.pet&&acted.current!==a.time&&Date.now()-a.time<2200?a.type:null
  acted.current=a?.time
  invoke('animate',director.current(mood,action)).catch(e=>say(String(e)))
 },[mood,s.show,s.pet,s.action?.time])
 useEffect(()=>{
  const a=s.action
  if(!a||a.id!==s.pet||Date.now()-a.time>2000)return
  const label=a.gain?'好感度 +'+a.gain:a.remaining?a.remaining+' 秒后可再获得好感':'今日好感已满'
  say(label)
  if(native&&s.show)invoke('feedback',feedback(a.remaining?a.remaining+' 秒后可加分':label,s.size)).catch(e=>say(String(e)))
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
  if(!native||!s.auto)return
  upgrade()
  const timer=setInterval(()=>upgrade(),86400000)
  return ()=>clearInterval(timer)
 },[s.auto])
 const mounted=usePreviewMounted()
 if(!mounted)return null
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
 <div className="dockpreview"><button aria-label="与伙伴挥手" className="hero" style={{'--align':s.dock/2,'--width':s.size*1.34+'px','--dx':dx*.4+'px','--dy':dy*.4+'px'}} onClick={()=>play('wave')}><Actor pet={s.pet} action={s.action} mood={mood}/></button>
 {tab==="停靠"&&<div className="prompt"><Icon name="plus"/><span>今天想聊点什么？</span><Icon name="mic"/><b><Icon name="up"/></b></div>}</div>
 {notice&&<strong>{notice}</strong>}
 <div className="actions">{Object.entries({wave:['挥挥手','wave'],work:['陪我工作','keyboard'],nap:['打个盹','moon']}).map(([id,[name,icon]])=><button key={id} onClick={()=>play(id)}><Icon name={icon}/>{name}</button>)}</div></div>
 <div className="sceneblock">
 <div className="row"><h3><Icon name="image"/>聊天背景</h3><small role="status">{native?sceneStatus(s.wall,walls):'仅预览'}</small><Toggle label="动态背景" on={s.wall} click={()=>patch({wall:!s.wall})}/></div>
 <div className="scenes">{Object.entries(scenes).map(([id,name])=><button key={id} aria-pressed={s.wall&&s.scene===id} onClick={()=>patch(applyScene(id))}><span style={{backgroundImage:'url(/thumb-scn-'+id+'.webp)'}}>{s.wall&&s.scene===id&&<i><Icon name="check"/></i>}</span><em>{name}</em></button>)}</div>
 </div>
 </section>
 <aside>

 {tab==='停靠'?<Calibration s={s} index={client} choose={choose} patch={patch} available={available}/>:<>
 <div className="collection"><Icon name="paw"/>伙伴图鉴</div><div className="choices">{Object.entries(pals).map(([id,name])=><button key={id} aria-label={name} aria-pressed={id===s.pet} onClick={()=>{select('伙伴');patch({pet:id,action:null})}}><img className="actor" alt="" src={'/thumb-'+id+'.webp'}/><div>{name}<small>{species[id]}</small></div>{id===s.pet&&<i><Icon name="check"/></i>}</button>)}</div>
 </>}
 <div className="row"><h3><Icon name="pin"/>输入框停靠</h3><Toggle label="锁定" on={s.locked} click={()=>patch({locked:!s.locked})}/></div>
 <div className="positions">{['左侧','居中','右侧'].map((name,i)=><button key={name} aria-pressed={s.locked&&i===s.dock} onClick={()=>{select('停靠');patch({dock:i,locked:true})}}><span className={'dockicon d'+i}/>{name}</button>)}</div>
 <div className="row dock-tip"><p>{s.locked?'跟随聊天输入框':'自由拖动，选停靠位置可锁定'}</p>
 <button onClick={()=>select(tab==='停靠'?'伙伴':'停靠')}>{tab==='停靠'?'返回伙伴':'位置校准'}</button></div>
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
 <hr/><div className="row"><h3>打字特效</h3><span className="fx-scope">Claude · Codex</span></div>
 <div className="typing-settings">
 <Toggle label="光标柔光与星星" on={s.typingFx} click={()=>patch({typingFx:!s.typingFx})}/>
 <label className="row">键盘敲击声<select aria-label="键盘敲击声" value={s.tapVolume} onChange={e=>patch({tapVolume:Number(e.target.value)})}>{['静音','轻柔','适中','清脆'].map((v,i)=><option key={v} value={i}>{v}</option>)}</select></label>
 <p>在 Claude 或 Codex 桌面端的聊天输入框打字时，星星从文字光标旁飘起。隐藏伙伴后仍可使用。</p>
 </div>
 <hr/><h4>互动与成长</h4><p>挥手、工作和打盹分别增加 2、4、3 点好感。每项互动冷却 30 秒，每只伙伴每天最多获得 60 点。</p>
 <h4>输入与隐私</h4><p>只使用输入框与光标位置、编辑变更通知和系统空闲时长。不会读取对话内容或记录按键。</p></article></div>}
 </main>
}
const root=document.getElementById('root')
createRoot(root).render(<App/>)
