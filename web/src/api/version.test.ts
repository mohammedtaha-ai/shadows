import {expect,it} from 'vitest'
import {compatibility} from './version'

const answer={product:'shadows',core:'0.1',protocols:{api:[1],events:[1],external_wait:[1]}}
it('an absent endpoint keeps legacy reads',()=>expect(compatibility('missing')).toEqual({kind:'older-core'}))
it('an older protocol set can run without either optional feature',()=>{
  expect(compatibility(answer)).toEqual({kind:'ok',streams:false,entryPages:false})
})
it('an incompatible API stops the window',()=>{
  expect(compatibility({...answer,protocols:{...answer.protocols,api:[2]}})).toEqual({kind:'mismatch',core:'0.1'})
})
