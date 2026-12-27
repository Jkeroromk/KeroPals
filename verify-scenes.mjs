// Vite copies public/ into frontendDist, which Tauri embeds in the executable.
import assert from 'node:assert/strict'
import {readFileSync} from 'node:fs'
import {scenes} from './src/state.mjs'

for(const id of Object.keys(scenes)){
 const file='scn-'+id+'.webp'
 const original=readFileSync('public/'+file)
 const bundled=readFileSync('dist/'+file)
 assert.equal(bundled.subarray(0,4).toString(),'RIFF',file)
 assert.equal(bundled.subarray(8,12).toString(),'WEBP',file)
 assert.equal(bundled.readUInt32LE(4)+8,bundled.length,file)
 assert.ok(bundled.length>32 && original.equals(bundled),'Incomplete bundled scene '+file)
}
console.log('Verified '+Object.keys(scenes).length+' bundled scenes')
