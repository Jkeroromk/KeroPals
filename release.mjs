import {readFileSync,copyFileSync,mkdirSync,writeFileSync} from 'node:fs'
import {createHash} from 'node:crypto'
const {version}=JSON.parse(readFileSync('src-tauri/tauri.conf.json'))
const installer=process.argv[2]||'src-tauri/target/release/bundle/nsis/Kero Pals_'+version+'_x64-setup.exe'
const signature=readFileSync(installer+'.sig','utf8').trim()
if(!signature)throw Error('Missing signature')
mkdirSync('release',{recursive:true})
const name='KeroPals-Setup.exe'
copyFileSync(installer,'release/'+name)
copyFileSync(installer+'.sig','release/'+name+'.sig')
const url='https://github.com/Jkeroromk/KeroPals/releases/download/v'+version+'/'+name
const manifest={version,pub_date:new Date().toISOString(),platforms:{'windows-x86_64':{url,signature}}}
writeFileSync('release/latest.json',JSON.stringify(manifest,null,2))
writeFileSync('release/SHA256SUMS',createHash('sha256').update(readFileSync(installer)).digest('hex')+'  '+name+'\n')
