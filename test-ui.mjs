// Exercise the production frontend in the same Chromium family as WebView2.
// The native window tracker still needs an interactive Windows IME check.
import assert from 'node:assert/strict'
import {chromium} from 'playwright-core'
import {preview} from 'vite'
import {scenes} from './src/state.mjs'

const server=await preview({preview:{host:'127.0.0.1',port:4180,strictPort:true}})
let browser
try{
 browser=await chromium.launch({channel:'msedge',headless:true})
 const page=await browser.newPage({viewport:{width:920,height:670}})
 page.setDefaultTimeout(10000)
 const errors=[]
 page.on('pageerror',e=>errors.push(e.message))
 await page.goto('http://127.0.0.1:4180/')
 const button=name=>page.getByRole('button',{name,exact:true})
 const wallpaper=page.getByRole('switch',{name:'动态背景'})
 const saved=()=>page.evaluate(()=>JSON.parse(localStorage.getItem('keropals.v5')))
 assert.equal(await wallpaper.getAttribute('aria-checked'),'true')
 await wallpaper.click()
 await page.reload()
 assert.equal(await wallpaper.getAttribute('aria-checked'),'false')
 assert.equal(await page.locator('.scenes [aria-pressed=true]').count(),0)
 // Re-select the already previewed scene while disabled, then every other one.
 for(const [id,name] of Object.entries(scenes).reverse()){
   await button(name).click()
   assert.equal(await wallpaper.getAttribute('aria-checked'),'true')
   assert.equal((await saved()).scene,id)
   assert.ok((await page.locator('.land').getAttribute('style')).includes('scn-'+id+'.webp'))
   assert.ok(await page.evaluate(async key=>{
     const image=new Image()
     image.src='/scn-'+key+'.webp'
     await image.decode()
     return image.naturalWidth>0 && image.naturalHeight>0
   },id))
 }
 console.log('All six scenes decoded and re-selection enabled the wallpaper')
 await button('位置校准').click()
 await button('右移 1 像素').click()
 await button('上移 1 像素').click()
 await button('Claude').click()
 await page.getByRole('slider',{name:'水平偏移'}).press('Home')
 assert.deepEqual((await saved()).calibration,[[1,-1],[-160,0]])
 for(const [width,height] of [[920,670],[1060,748]]){
   await page.setViewportSize({width,height})
   const layout=await page.locator('.calibration').evaluate(panel=>{
     const r=panel.getBoundingClientRect()
     return {fits:r.left>=0&&r.right<=innerWidth&&r.top>=0&&r.bottom<=innerHeight,
       overflow:panel.scrollWidth-panel.clientWidth}
   })
   assert.ok(layout.fits && layout.overflow<=1,JSON.stringify(layout))
 }
 await page.reload()
 await button('停靠').click()
 await button('重置 ChatGPT 的位置').click()
 assert.deepEqual((await saved()).calibration,[[0,0],[-160,0]])
 console.log('Calibration controls, small window, persistence and isolated reset passed')
 await button('返回伙伴').click()
 await button('小橘').click()
 await button('偏好设置').click()
 const effects=page.getByRole('switch',{name:'按键柔光与星星'})
 const volume=page.getByRole('combobox',{name:'键盘敲击声'})
 assert.equal(await effects.getAttribute('aria-checked'),'true')
 await effects.click()
 await volume.selectOption('0')
 await page.reload()
 await button('偏好设置').click()
 assert.equal(await effects.getAttribute('aria-checked'),'false')
 assert.equal(await volume.inputValue(),'0')
 await effects.click()
 await volume.selectOption('1')
 const before=(await saved()).profiles
 await button('预览敲击').click()
 await page.waitForSelector('.hero .actor[data-keys=up]')
 assert.deepEqual((await saved()).profiles,before)
 console.log('Typing effect, sound controls and reward-free preview passed')
 await page.waitForSelector('.hero .actor[data-pose]')
 await button('陪我工作').click()
 await page.waitForSelector('.hero .actor[data-keys=up]')
 const samples=await page.locator('.hero canvas').evaluate(async canvas=>{
   const ctx=canvas.getContext('2d')
   let seen=0,blank=0
   const until=performance.now()+1800
   while(performance.now()<until){
     await new Promise(resolve=>requestAnimationFrame(resolve))
     const rgba=ctx.getImageData(0,0,canvas.width,canvas.height).data
     let opaque=0
     for(let i=3;i<rgba.length;i+=4*97)if(rgba[i]>128)opaque++
     seen++
     if(opaque<100)blank++
   }
   return {seen,blank}
 })
 console.log('Rendered fox typing samples',samples)
 assert.ok(samples.seen>0)
 assert.equal(samples.blank,0)
 assert.deepEqual(errors,[])
}finally{
 await browser?.close()
 server.httpServer.close()
}
