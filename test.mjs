import assert from 'node:assert/strict'
import {initial,interact} from './src/state.mjs'
const now=new Date(2026,11,25,10)
let s=interact(initial,'wave',now)
assert.equal(s.profiles.doudou.xp,2)
assert.equal(interact(s,'wave',now).action.gain,0)
assert.equal(interact({...s,pet:'fox'},'wave',now).profiles.fox.xp,2)
for(let i=1;i<=20;i++)s=interact(s,'work',new Date(+now+31000*i))
assert.equal(s.profiles.doudou.xp,60)
assert.equal(interact(s,'nap',new Date(2026,11,26)).profiles.doudou.xp,63)
console.log('Growth checks passed')
