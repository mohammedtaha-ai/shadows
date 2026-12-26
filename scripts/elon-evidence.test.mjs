import {test} from 'node:test'
import assert from 'node:assert/strict'
import {createHash} from 'node:crypto'
import {mkdtempSync,writeFileSync,rmSync} from 'node:fs'
import {tmpdir} from 'node:os'
import {join} from 'node:path'
import {spawnSync} from 'node:child_process'
import {fileURLToPath} from 'node:url'

test('independent evidence files must match the pinned bytes and be distinct',t=>{
  const dir=mkdtempSync(join(tmpdir(),'elon-proof-'))
  t.after(()=>rmSync(dir,{recursive:true,force:true}))
  const cli=fileURLToPath(new URL('./elon-evidence.mjs',import.meta.url))
  const run=(...files)=>spawnSync(process.execPath,[cli,'plan','receipt',...files],{cwd:dir,encoding:'utf8',windowsHide:true})
  const scope={revision:'r',project:'p',implementer:'a',planRef:'ref'}
  const save=(file,data)=>writeFileSync(join(dir,file),JSON.stringify(data))
  const files=['before','after','controls']
  const plan={...scope,questions:[],owner:'team',purpose:'test',rules:['rule']}
  save('plan',plan)
  save('receipt',{...scope,format:'elon-evidence/v1',authority:'personal',releaseAuthorized:false,issue:'test',
    red:true,green:true,controlsPassed:true,reviewer:'b',before:'before',after:'after',controls:'controls'})
  assert.equal(JSON.parse(run().stdout).referencesVerified,false)
  const digests={}
  for(const name of files){
    writeFileSync(join(dir,name),name)
    digests[name]=createHash('sha256').update(name).digest('hex')
  }
  save('plan',{...plan,digests})
  assert.notEqual(run().status,0)
  assert.equal(JSON.parse(run(...files).stdout).referencesVerified,true)
  assert.notEqual(run('before','controls','after').status,0)
  writeFileSync(join(dir,'after'),'before')
  assert.notEqual(run(...files).status,0)
  save('plan',{...plan,digests:{...digests,after:digests.before}})
  assert.notEqual(run(...files).status,0)
})
