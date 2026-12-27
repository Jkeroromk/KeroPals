// Run only after changing the keyboard or drawing cues. No browser is needed
// for packaging. Layout mirrors Props::load in src-tauri/src/companion.rs.
import {chromium} from 'playwright-core'
import {build} from 'vite'
import {writeFileSync} from 'node:fs'
const browser=await chromium.launch({channel:'msedge',headless:true})
try{
 const page=await browser.newPage()
 for(const name of ['keyboard','cues']){
  const bundle=await build({configFile:false,build:{write:false,lib:{
   entry:'src/engine/'+name+'.js',name,formats:['iife']
  }}})
  await page.addScriptTag({content:bundle[0].output[0].code})
 }
 const result=await page.evaluate(()=>{
  const canvas=document.createElement('canvas')
  canvas.width=1440
  canvas.height=2432
  const ctx=canvas.getContext('2d')
  function tile(i,cols,width,height,firstRow,left,top,paint){
   const x=(i%cols)*width,y=firstRow+Math.floor(i/cols)*height
   ctx.save()
   ctx.beginPath()
   ctx.rect(x,y,width,height)
   ctx.clip()
   ctx.translate(x-left,y-top)
   paint()
   ctx.restore()
  }
  for(let i=0;i<50;i++){
   const k=i%25
   const pressure=k>12?[0,(k-12)/12]:[k/12,0]
   tile(i,5,288,80,0,21,238,()=>window.keyboard.drawKeyboard(ctx,1,pressure,i>=25))
  }
  for(let i=0;i<57;i++)
   tile(i,12,112,168,800,-52,-20,()=>window.cues.drawCue(ctx,'sleep',i*1000/30))
  for(let i=0;i<23;i++)
   tile(i,4,360,132,1640,0,48,()=>window.cues.drawCue(ctx,'gleam',i*1000/30))
  const data=canvas.toDataURL('image/webp',.99)
  if(!data.startsWith('data:image/webp;'))throw Error('Missing WebP encoder')
  return data.split(',')[1]
 })
 writeFileSync('public/companion-props.webp',Buffer.from(result,'base64'))
}finally{await browser.close()}
