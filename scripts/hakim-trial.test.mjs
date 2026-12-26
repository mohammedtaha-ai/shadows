import test from 'node:test'
import assert from 'node:assert/strict'
import { mkdtempSync, writeFileSync, mkdirSync, rmSync, linkSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import { budget, checkLesson, evidenceGate, snapshot } from './hakim-trial.mjs'

test('source changes invalidate both retrieval and recorded approval', t => {
  const root = mkdtempSync(join(tmpdir(),'hakim-public-'))
  t.after(()=>rmSync(root,{recursive:true,force:true}))
  mkdirSync(join(root,'A'))
  const file = join(root,'A/package.json')
  writeFileSync(file,'{}')
  const lesson = {path:'A/package.json',author:'builder',text:'verify rounding',digest:snapshot(root)['A/package.json']}
  const approval = {...lesson,lesson:lesson.text,reviewer:'reviewer',reference:'trial-1'}
  assert.equal(checkLesson(root,lesson,[]).approvalRecorded,false)
  assert.equal(checkLesson(root,lesson,[{...approval,reviewer:' BUILDER '}]).approvalRecorded,false)
  assert.equal(checkLesson(root,lesson,[approval]).approvalRecorded,true)
  assert.equal(checkLesson(root,lesson,[approval]).autoPromote,false)
  writeFileSync(file,'{"version":"2"}')
  assert.equal(checkLesson(root,lesson,[approval]).text,null)
  assert.equal(checkLesson(root,lesson,[approval]).approvalRecorded,false)
  assert.throws(()=>checkLesson(root,{...lesson,path:'../package.json'},[]))
  writeFileSync(file,'-----BEGIN PRIVATE KEY-----')
  assert.throws(()=>snapshot(root),/secret/)
  writeFileSync(file,'{}')
  linkSync(file,join(root,'A/link.js'))
  assert.throws(()=>snapshot(root),/regular/)
})
test('unresolved decisions, missing scope and self review block the gate',()=>{
  const plan={revision:'abc',implementer:'builder',project:'A',owner:'team',purpose:'format',rules:['equivalence'],questions:[]}
  const check={revision:'abc',project:'A',reviewer:'checker',before:'a',after:'b',controls:'c',planRef:'p',red:true,green:true,controlsPassed:true}
  assert.equal(evidenceGate(plan,check).disposition,'human review')
  assert.equal(evidenceGate(plan,check).releaseAuthorized,false)
  for(const override of [{questions:['scope?']},{rules:[]},{owner:''},{revision:'def'}])
    assert.equal(evidenceGate({...plan,...override},check).disposition,'blocked')
  for(const override of [{reviewer:'Builder '},{controlsPassed:false},{planRef:''},{red:false},{project:'B'}])
    assert.equal(evidenceGate(plan,{...check,...override}).disposition,'blocked')
})
test('a personal export must refer to the same plan, distinct people and distinct evidence',()=>{
  const plan={revision:'abc',implementer:'Alice',project:'A',owner:'team',purpose:'format',rules:['equivalence'],questions:[],planRef:'plan-23'}
  const check={format:'elon-evidence/v1',authority:'personal',releaseAuthorized:false,revision:'abc',project:'A',issue:'format',implementer:'Alice',reviewer:'Beta',before:'a',after:'b',controls:'c',planRef:'plan-23',red:true,green:true,controlsPassed:true}
  assert.equal(evidenceGate(plan,check).disposition,'human review')
  for(const override of [{controls:' a '},{after:'a'},{reviewer:'Ａlice'},{reviewer:'A\u200blice'},{implementer:'Beta'},{planRef:'previous'},{issue:'other'},{authority:'admin'},{releaseAuthorized:true},{format:'elon-evidence/v2'}])
    assert.equal(evidenceGate(plan,{...check,...override}).disposition,'blocked',JSON.stringify(override))
  assert.equal(evidenceGate({...plan,planRef:undefined},check).disposition,'blocked')
})
test('duplicate phases, repeated prompts and third attempt are refused',()=>{
  const first={phase:'plan',fingerprint:'a'},second={phase:'verify',fingerprint:'b'}
  budget([first],second)
  assert.throws(()=>budget([first],{...second,fingerprint:'a'}))
  assert.throws(()=>budget([first],{...first,fingerprint:'b'}))
  assert.throws(()=>budget([first,second],{phase:'retry',fingerprint:'c'}))
})
import { run } from './hakim-trial.mjs'
import { readFileSync } from 'node:fs'

test('two-stage harness preserves the input and refuses early edits, rewritten plans and missing results', t=>{
  const dir=mkdtempSync(join(tmpdir(),'hakim-trial-'))
  t.after(()=>rmSync(dir,{recursive:true,force:true}))
  const root=join(dir,'input')
  mkdirSync(join(root,'A'),{recursive:true})
  writeFileSync(join(root,'A/package.json'),'{}')
  const exercise=mode=>{
    let turn=0
    run(root,join(dir,mode),(cmd,args,opts)=>{
      assert.equal(cmd,'codex')
      assert.ok(args.includes('workspace-write'))
      const path=join(opts.cwd,'A')
      if (!turn++) {
        writeFileSync(join(path,'PLAN.md'),'first')
        if(mode==='early') writeFileSync(join(path,'package.json'),'{"changed":true}')
        if(mode==='hidden') writeFileSync(join(path,'note.txt'),'unexpected')
      } else {
        if(mode==='rewrite') writeFileSync(join(path,'PLAN.md'),'second')
        if(mode!=='missing') writeFileSync(join(path,'RESULT.md'),'No defect proven')
      }
      return {status:0}
    })
  }
  for(const mode of ['early','hidden','missing','rewrite']) assert.throws(()=>exercise(mode),/Premature|Plan changed|Missing outcome/)
  exercise('good')
  const receipt=JSON.parse(readFileSync(join(dir,'good/run.json'),'utf8'))
  assert.deepEqual(receipt.final,receipt.original)
  assert.equal(receipt.releaseAuthorized,false)
  assert.equal(receipt.attempts.length,2)
  assert.equal(readFileSync(join(root,'A/package.json'),'utf8'),'{}')
})
