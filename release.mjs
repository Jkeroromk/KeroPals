import assert from 'node:assert/strict'
import {createHash,createPublicKey,verify} from 'node:crypto'
import {readFileSync,copyFileSync,mkdirSync,writeFileSync} from 'node:fs'
import {join} from 'node:path'

const json=path=>JSON.parse(readFileSync(path,'utf8'))
const {version,plugins:{updater}}=json('src-tauri/tauri.conf.json')
const lock=json('package-lock.json')
for(const item of [json('package.json'),lock,lock.packages['']]){
  assert.equal(item.version,version,'Frontend and updater versions differ')
}
const name='KeroPals-Setup.exe'
const url='https://github.com/Jkeroromk/KeroPals/releases/download/v'+version+'/'+name
const sha=bytes=>createHash('sha256').update(bytes).digest('hex')+'  '+name
const decode=s=>Buffer.from(s,'base64')
const unpack=s=>decode(s).toString('utf8').trim().split(/\r?\n/)

// Tauri wraps a minisign public key and detached signature in base64.
// Check both the installer and the trusted comment before publishing.
function verifyInstaller(bytes,signature){
  const key=decode(unpack(updater.pubkey)[1])
  const [,encoded,comment,globalSig]=unpack(signature)
  const raw=decode(encoded)
  assert.equal(key.length,42)
  assert.equal(raw.length,74)
  assert.equal(key.toString('ascii',0,2),'Ed')
  const algo=raw.toString('ascii',0,2)
  assert.ok(algo==='ED'||algo==='Ed','Unsupported signature format')
  assert.deepEqual(key.subarray(2,10),raw.subarray(2,10),'Updater key ID mismatch')
  const pub=createPublicKey({format:'jwk',key:{kty:'OKP',crv:'Ed25519',x:key.subarray(10).toString('base64url')}})
  const data=algo==='ED'?createHash('blake2b512').update(bytes).digest():bytes
  const sig=raw.subarray(10)
  assert.ok(verify(null,data,pub,sig),'Invalid installer signature')
  assert.match(comment,/^trusted comment: /)
  const trusted=Buffer.concat([sig,Buffer.from(comment.slice('trusted comment: '.length))])
  assert.ok(verify(null,trusted,pub,decode(globalSig)),'Invalid trusted comment')
}

const verifyOnly=process.argv[2]==='--verify'
const dir=verifyOnly?(process.argv[3]||'release'):'release'
const file=part=>join(dir,part)
if(!verifyOnly){
  const installer=process.argv[2]||'src-tauri/target/release/bundle/nsis/Kero Pals_'+version+'_x64-setup.exe'
  const signature=readFileSync(installer+'.sig','utf8').trim()
  const bytes=readFileSync(installer)
  verifyInstaller(bytes,signature)
  mkdirSync(dir,{recursive:true})
  copyFileSync(installer,file(name))
  copyFileSync(installer+'.sig',file(name+'.sig'))
  const manifest={version,pub_date:new Date().toISOString(),platforms:{'windows-x86_64':{url,signature}}}
  writeFileSync(file('latest.json'),JSON.stringify(manifest,null,2)+'\n')
  writeFileSync(file('SHA256SUMS'),sha(bytes)+'\n')
}

const manifest=json(file('latest.json'))
const bytes=readFileSync(file(name))
const signature=readFileSync(file(name+'.sig'),'utf8').trim()
assert.equal(manifest.version,version)
assert.ok(Number.isFinite(Date.parse(manifest.pub_date)))
assert.deepEqual(manifest.platforms['windows-x86_64'],{url,signature})
assert.equal(readFileSync(file('SHA256SUMS'),'utf8').trim(),sha(bytes))
verifyInstaller(bytes,signature)
console.log('Windows x64 release verified',version,url,'\n'+sha(bytes))
