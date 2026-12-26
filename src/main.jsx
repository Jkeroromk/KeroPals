import {createSceneMotion} from './scenes-motion'
import React,{useEffect,useState,useRef} from 'react'
import {createRoot} from 'react-dom/client'
import {isTauri,invoke} from '@tauri-apps/api/core'
import {getCurrentWindow,LogicalSize} from '@tauri-apps/api/window'
import {check} from '@tauri-apps/plugin-updater'
import {relaunch} from '@tauri-apps/plugin-process'
import {createDoudou} from '../Doudou-Preview/source/player'
import {initial,pals,interact} from './state.mjs'
import './style.css'

const native=isTauri(), win=native&&getCurrentWindow(), mode=win?.label||'main'
document.documentElement.dataset.surface=mode
const key='keropals.v5'
function read(){
 try{return {...initial,...JSON.parse(localStorage.getItem(key))}}catch{return initial}
}
function load(src){
 const img=new Image()
 img.src='/'+src+'.webp'
 return img.decode().then(()=>img)
}
function Actor({pet,action,still=false}){
 const ref=useRef(),current=useRef()
 current.current=action
 useEffect(()=>{
  let stopped=false,timer
  Promise.all([load(pet),load(pet+'-extra')]).then(([atlas,extra])=>{
   if(stopped)return
   const player=createDoudou(ref.current,atlas,{extra,scale:still?1:2,look:{character:pet}})
   if(still){player.still(3);return}
   player.smooth(true)
   let track,last,start=0,count=0
   function tick(){
    const now=performance.now(),a=current.current
    const trigger=a?.id===pet&&a.time!==last&&Date.now()-a.time<2200
    if(trigger||!track||now-start>=track.duration){
     last=a?.time
     track=player.startAction(trigger?a.type:['look','rest','work','rest','nap'][count++%5])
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
 return <div className={mode==="wall"?"land chat":"land"} style={{backgroundImage:'url(/scn-'+s.scene+'.webp)'}}><canvas ref={ref}/>{mode!=='wall'&&<div className="hero"><Actor pet={s.pet} action={s.action}/></div>}</div>
}
function Toggle({label,on,click}){
 return <button className="toggle" role="switch" aria-checked={on} onClick={click}>{label}<i/></button>
}
function App(){
 const [s,set]=useState(read),[notice,say]=useState(''),[status,report]=useState(''),[busy,wait]=useState(false),[update,offer]=useState(null)
 const pointer=useRef(null)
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
  if(native&&mode==='main')invoke('configure',{visible:s.show,locked:s.locked,effect:s.wall}).catch(e=>say(String(e)))
 },[s.show,s.locked,s.wall])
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
 onPointerCancel={()=>pointer.current=null}><Actor pet={s.pet} action={s.action}/>{notice&&<strong>{s.action?.remaining ? s.action.remaining+' 秒后再互动' : notice}</strong>}</button>
 const xp=s.profiles[s.pet]?.xp||0,lv=Math.min(50,1+Math.floor(xp/100))
 return <main>
 <header><h2>✿　Kero Pals</h2><span>设置中心　 /　 5.0.1</span></header>
 <div className="columns"><section><div className="stage"><Landscape s={s}/><label>●　{pals[s.pet]} 在身边</label>{notice&&<strong>{notice}</strong>}</div>
 <article><div className="row"><h1>{pals[s.pet]} <sup>Lv. {lv}</sup></h1><span>♥　{lv===50?'已满级':xp%100+' / 100'}</span></div>
 <progress max="100" value={lv===50?100:xp%100}/>
 <div className="actions">{Object.entries({wave:'挥挥手',work:'陪我工作',nap:'打个盹'}).map(([id,name])=><button key={id} onClick={()=>play(id)}>{name}</button>)}</div>
 <p>每项互动间隔 30 秒可获得好感，每天最多 60 点。</p></article></section>
 <aside><h3>选择伙伴</h3><div className="choices">{Object.entries(pals).map(([id,name])=><button key={id} aria-pressed={id===s.pet} onClick={()=>patch({pet:id,action:null})}><Actor pet={id} still/>{name}</button>)}</div>
 <Toggle label="显示伙伴" on={s.show} click={()=>patch({show:!s.show})}/>
 <Toggle label="锁定聊天输入框" on={s.locked} click={()=>patch({locked:!s.locked})}/>
 <div className="row">窗口大小 <span>{s.size} px</span></div><input aria-label="窗口大小" type="range" min="136" max="320" step="8" value={s.size} onChange={e=>patch({size:+e.target.value})}/>
 <p>{s.locked?'跟随当前 ChatGPT 或 Claude 输入框，切走时隐藏。':'拖动伙伴移动位置，右键打开设置。'}</p>
 <hr/><Toggle label="聊天动态背景" on={s.wall} click={()=>native?patch({wall:!s.wall}):say('请在桌面版中应用壁纸')}/>
 <p style={{marginBottom:10}}>仅在 ChatGPT 和 Claude 窗口内显示</p><div className="scenes">{Object.entries({sakura:'樱花',rain:'雨夜',stars:'星空',snow:'初雪',forest:'森林',aurora:'极光'}).map(([id,name])=><button key={id} aria-pressed={s.scene===id} onClick={()=>patch({scene:id})}>{name}</button>)}</div>
 <hr/><Toggle label="自动检查更新" on={s.auto} click={()=>patch({auto:!s.auto})}/>
 <div className="row"><p>{status||'GitHub Releases'}</p><button className="link" disabled={busy} onClick={()=>upgrade(!!update)}>{update?'安装并重启':'检查更新'}</button></div></aside></div>
 <footer>Jkeroro Studio　 ·　成长记录保存在本机<button className="link" onClick={()=>native&&invoke('quit')}>退出 Kero Pals</button></footer>
 </main>
}
createRoot(document.getElementById('root')).render(<App/>)
