// Vite copies public/ into frontendDist, which Tauri embeds in the executable.
import assert from 'node:assert/strict'
import {readFileSync} from 'node:fs'
import {pals,scenes} from './src/state.mjs'

const assets=[
 ...Object.keys(scenes).flatMap(id=>['scn-'+id,'thumb-scn-'+id]),
 ...Object.keys(pals).flatMap(id=>[id,id+'-extra','thumb-'+id]),
 'companion-props'
]
for(const id of assets){
 const file=id+'.webp'
 const original=readFileSync('public/'+file)
 const bundled=readFileSync('dist/'+file)
 assert.equal(bundled.subarray(0,4).toString(),'RIFF',file)
 assert.equal(bundled.subarray(8,12).toString(),'WEBP',file)
 assert.equal(bundled.readUInt32LE(4)+8,bundled.length,file)
 assert.ok(bundled.length>32 && original.equals(bundled),'Incomplete bundled asset '+file)
}
console.log('Verified '+assets.length+' bundled assets, including native companion layers')
