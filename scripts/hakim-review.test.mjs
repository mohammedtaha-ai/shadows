import test from 'node:test'
import assert from 'node:assert/strict'
import {ids,inspect} from './hakim-review.mjs'
const now = Date.parse('2026-01-02T00:00:00.000Z')
const policy = {scope:['demo',''],revision:'one'}
const valid = {format:'hakim-review/v1',authority:'personal',...policy,entries:ids.map(id=>({
 id,source:'Automated check',revision:'one',time:new Date(now-1).toISOString(),state:'Verified',ref:'log/'+id
})),blockers:[],exceptions:[],stale:[],unchecked:[],partial:[]}
test('a complete personal review never authorizes release',()=>{
 assert.deepEqual(inspect(valid,policy,now),{releaseAuthorized:false,disposition:'requires human review',issues:[]})
})
test('Elon receipts retain the same restrictions as legacy personal reviews',()=>{
 assert.deepEqual(inspect({...valid,format:'elon-review/v1'},policy,now),inspect(valid,policy,now))
 assert.throws(()=>inspect({...valid,format:'elon-review/v2'},policy,now))
})
test('rejects a stale scope, revision, duplicate, hidden failure or omitted row',()=>{
 for (const change of [r=>r.scope[0]='other',r=>r.revision='other',r=>r.entries.push(r.entries[0]),
 r=>r.entries[0].state='Failed',r=>r.entries.pop(),r=>r.unchecked.push('Q001')]) {
  const receipt=structuredClone(valid)
  change(receipt)
  assert.throws(()=>inspect(receipt,policy,now))
 }
})
test('a stale row and a synthetic result cannot count as verified',()=>{
 const r=structuredClone(valid)
 r.stale.push(r.entries.pop().id)
 r.entries[0].ref='SYNTHETIC-001'
 assert.equal(inspect(r,policy,now).issues.length,2)
})
test('tracks a scoped exception, rejects self approval, invalid dates and expiry',()=>{
 const r=structuredClone(valid)
 const row=r.entries.find(e=>e.id==='X073')
 row.state='Not applicable'
 r.exceptions.push(row.id)
 const waiver={reason:row.ref,approvalRef:'demo-record',approver:'B',owner:'A',expires:new Date(now+1).toISOString()}
 const p={...policy,exceptions:{X073:waiver}}
 assert.equal(inspect(r,policy,now).issues.length,1)
 assert.equal(inspect(r,p,now).issues.length,0)
 assert.equal(inspect(r,p,now+1).issues.length,1)
 waiver.approver=' a '
 assert.equal(inspect(r,p,now).issues.length,1)
 waiver.approver='B'
 waiver.expires='2026-02-31T12:00:00.000Z'
 assert.equal(inspect(r,p,now).issues.length,1)
})
