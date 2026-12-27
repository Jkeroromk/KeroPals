// Verify the production settings page does not drive animation at frame rate.
// Measure the actual desktop renderer separately with tests/Measure-Kero.ps1.
import assert from 'node:assert/strict'
import {chromium} from 'playwright-core'
import {preview} from 'vite'
const server=await preview({preview:{host:'127.0.0.1',port:4182,strictPort:true}})
const b=await chromium.launch({channel:'msedge',headless:true})
try{
 const page=await b.newPage({viewport:{width:1060,height:748},deviceScaleFactor:1.25})
 page.setDefaultTimeout(14000)
 const errors=[]
 page.on('pageerror',e=>errors.push(e.message))
 await page.addInitScript(()=>{
  window.isTauri=true
  localStorage.setItem('keropals.v5',JSON.stringify({size:98,auto:false,wall:true,pet:'fox',scene:'aurora'}))
  window.stats={frames:0,plans:[],reads:0,config:[],feedback:0}
  window.__TAURI_INTERNALS__={
   metadata:{currentWindow:{label:'main'},currentWebview:{label:'main'}},
   invoke:async(cmd,p)=>{
    if(cmd==='activity'){
     stats.reads++
     return [false,0,false,1,1,0]
    }
    if(cmd==='configure')stats.config.push(p)
    if(cmd==='feedback'&&p.rgba.length>4*p.width)stats.feedback++
    if(cmd==='animate'){
     const loop=p.frames.slice(p.loopAt)
     stats.plans.push({
      intro:p.loopAt,count:loop.length,keys:loop.some(f=>f[3]===255),
      extra:loop.some(([a,b])=>a>=132||b>=132),
      sleep:loop.some(f=>f[5]>0&&f[5]<=57),
      wave:p.frames.some(f=>f[5]>=58)
     })
    }
   }
  }
  const proto=CanvasRenderingContext2D.prototype
  const draw=proto.drawImage
  proto.drawImage=function(...args){
   if(this.canvas.isConnected)stats.frames++
   return draw.apply(this,args)
  }
 })
 await page.goto('http://127.0.0.1:4182/')
 await page.waitForFunction(()=>stats.frames>=3&&stats.plans.length===1)
 const snapshot=()=>page.evaluate(()=>stats)
 const visible=value=>page.evaluate(value=>{
  window.__keroHidden=!value
  window.dispatchEvent(new Event('kero-visibility'))
 },value)
 await visible(false)
 const initial=await snapshot()
 assert.equal(initial.config[0].pet,'fox')
 assert.equal(initial.config[0].size,98)
 assert.equal(initial.plans[0].keys,false)
 const emit=sample=>page.evaluate(detail=>window.dispatchEvent(new CustomEvent('kero-activity',{detail})),sample)
 const sleep=[false,301000,false,1,1,0]
 let count=1
 for(const [sample,keys,extra,asleep] of [
   [[false,0,true,1,1,0],true,true,false],
   [[false,0,false,1,1,0],false,false,false],
   [[true,0,false,1,1,0],true,false,false],
   [sleep,false,false,true]
 ]){
  await emit(sample)
  await page.waitForFunction(n=>stats.plans.length>=n,++count)
  const plan=(await snapshot()).plans.at(-1)
  assert.ok(plan.count>40&&plan.intro>0)
  assert.deepEqual([plan.keys,plan.extra,plan.sleep],[keys,extra,asleep])
 }
 for(let i=0;i<8;i++)await emit(sleep)
 await page.waitForSelector('main',{state:'detached'})
 const hidden=await snapshot()
 assert.equal(hidden.frames,initial.frames)
 assert.equal(hidden.reads,1)
 assert.equal(hidden.plans.length,count)
 await page.evaluate(()=>window.dispatchEvent(new Event('kero-wave')))
 await page.waitForFunction(()=>stats.feedback===1&&stats.plans.at(-1).wave)
 assert.equal(await page.evaluate(()=>JSON.parse(localStorage.getItem('keropals.v5')).profiles.fox.xp),2)
 await visible(true)
 await page.waitForFunction(n=>stats.frames>n+2,initial.frames)
 const resumed=await snapshot()
 assert.equal(resumed.reads,1)
 assert.equal(resumed.plans.length,count+1)
 assert.deepEqual(errors,[])
 console.log('One initial activity read. No hidden presentation, polling or duplicate motion plans.')
 console.log('Hidden native wave, feedback label, growth, agent, typing, sleep and preview resume passed.')
 await page.close()
}finally{await b.close();server.httpServer.close()}
