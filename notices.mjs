import fs from 'node:fs'
import path from 'node:path'
import os from 'node:os'
const root=path.join(process.env.CARGO_HOME||path.join(os.homedir(),'.cargo'),'registry','src')
const registry=fs.readdirSync(root).map(i=>path.join(root,i))
const notices=new Map(),missing=[]
function add(label,dir){
 const names=fs.readdirSync(dir).filter(name=>/^(license|licence|copying|notice|copyright|unlicense)([-_.]|$)/i.test(name)&&fs.statSync(path.join(dir,name)).isFile())
 if(!names.length)missing.push(label)
 for(const name of names){
  const content=fs.readFileSync(path.join(dir,name),'utf8').trim()
  notices.set(content,[...(notices.get(content)||[]),label+' / '+name])
 }
}
for(const match of fs.readFileSync('src-tauri/Cargo.lock','utf8').matchAll(/\[\[package\]\]\s+name = "(.+?)"\s+version = "(.+?)"\s+source = "registry/g)){
 const id=match[1]+'-'+match[2]
 const dir=registry.map(d=>path.join(d,id)).find(d=>fs.existsSync(d))
 if(dir)add(id,dir)
}
for(const name of ['react','react-dom','scheduler','@tauri-apps/api','@tauri-apps/plugin-updater','@tauri-apps/plugin-process'])add(name,'node_modules/'+name)
fs.writeFileSync('src-tauri/THIRD-PARTY.txt',Array.from(notices,([content,packages])=>packages.join('\n')+'\n\n'+content).join('\n\n'+'='.repeat(72)+'\n\n'))
console.log('Packages without root license files:',missing)
