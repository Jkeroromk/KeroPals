// Run once after changing the art. The desktop build ships the resulting
// thumbnails and needs neither a browser nor a local server at build time.
import {chromium} from 'playwright-core'
import {build} from 'vite'
import {readFileSync,writeFileSync} from 'node:fs'
import {pals,scenes} from './src/state.mjs'

const bundle=await build({configFile:false,build:{write:false,lib:{
 entry:'Doudou-Preview/source/player.js',name:'player',formats:['iife']
}}})
const browser=await chromium.launch({channel:'msedge',headless:true})
try{
 const page=await browser.newPage()
 await page.addScriptTag({content:bundle[0].output[0].code})
 for(const id of [...Object.keys(pals),...Object.keys(scenes).map(key=>'scn-'+key)]){
  const src=readFileSync('public/'+id+'.webp').toString('base64')
  const result=await page.evaluate(async({id,src})=>{
   const art=new Image()
   art.src='data:image/webp;base64,'+src
   await art.decode()
   const scene=id.startsWith('scn-')
   let source=art
   if(!scene){
    const host=document.createElement('div')
    source=document.createElement('canvas')
    host.append(source)
    window.player.createDoudou(host,art,{look:{character:id}}).still(3)
   }
   const out=document.createElement('canvas')
   out.width=scene?384:228
   out.height=scene?Math.round(out.width*art.height/art.width):228
   const ctx=out.getContext('2d')
   ctx.imageSmoothingQuality='high'
   ctx.drawImage(source,0,0,out.width,out.height)
   if(!ctx.getImageData(0,0,out.width,out.height).data.some((v,i)=>i%4===3&&v))throw Error(id)
   return out.toDataURL('image/webp',.94).split(',')[1]
  },{id,src})
  writeFileSync('public/thumb-'+id+'.webp',Buffer.from(result,'base64'))
 }
}finally{await browser.close()}
