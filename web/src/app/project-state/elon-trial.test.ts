import { expect, it } from 'vitest'
import { comparable, draftFor, readTrial } from './elon-trial'
it('treats formatting marks and compatibility variants consistently in review evidence',()=>{
  expect(comparable(' Ａli\u200bce ')).toBe('Alice')
  expect(comparable(' \u200f ')).toBe('')
  expect(comparable(' دليل ١ ')).toBe('دليل ١')
})

const digest = '0'.repeat(64)
const step = { started:'2026-01-01T00:00:00.000Z', finished:'2026-01-01T00:00:01.000Z', plans:{ A:digest }, exit:0 }
const plan = {...step, phase:'plan', fingerprint:digest}
const verify = {...step, started:step.finished, phase:'verify', fingerprint:'a'.repeat(64)}
const report = { engine:'Codex CLI', approval:'review required', original:{'A/package.json':digest}, attempts:[plan,verify] }
it('reports counts without exposing pasted data',()=>{
  expect(readTrial(JSON.stringify({...report, final:{'A/package.json':verify.fingerprint}}))).toEqual({packages:1,files:1,changed:1})
})
it('rejects altered, overlapping, unsuccessful or incomplete runs',()=>{
  for (const diff of [{attempts:[plan]}, {attempts:[verify,plan]}, {final:{}}, {releaseAuthorized:true}, {original:{'../package.json':digest}},
    ...[{plans:{A:verify.fingerprint}}, {exit:1}, {started:step.started}, {plans:{}}, {fingerprint:digest}].map(change=>({attempts:[plan,{...verify,...change}]}))]) {
    expect(()=>readTrial(JSON.stringify({...report,...diff}))).toThrow()
  }
  expect(()=>readTrial(' '.repeat(524289))).toThrow()
})
it('scopes the task to its revision, carries blockers and omits old plans during discovery',()=>{
  const text = draftFor('plan','logic',false,' r ','x','stale',['Q001'])
  expect(text).toContain('"revision":"r"')
  expect(text).toContain('Q001')
  expect(text).not.toContain('stale')
  expect(draftFor('verify','data',true,'r','x','plan.md',[])).toContain('plan.md')
})
