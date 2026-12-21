import {expect,it} from 'vitest'
import {compatibility} from './version'

const answer={product:'shadows',core:'0.1',protocols:{api:[2],entry_pages:[1],events:[1],external_wait:[1]}}
it('an absent endpoint is an older Core',()=>expect(compatibility('missing')).toEqual({kind:'mismatch',core:null,older:true}))
it('a Core without streams runs on the per-key routes',()=>{
  expect(compatibility(answer)).toEqual({kind:'ok',streams:false})
})
it('a Core without entry_pages is refused as older',()=>{
  expect(compatibility({...answer,protocols:{...answer.protocols,entry_pages:undefined}})).toEqual({kind:'mismatch',core:'0.1',older:true})
})
it('an incompatible API stops the window',()=>{
  expect(compatibility({...answer,protocols:{...answer.protocols,api:[3]}})).toEqual({kind:'mismatch',core:'0.1',older:false})
})
