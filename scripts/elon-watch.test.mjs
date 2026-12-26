import {watch} from './elon-watch.mjs'
import test from 'node:test'
import assert from 'node:assert/strict'
import {mkdtemp,readFile,readdir,rm} from 'node:fs/promises'
import {tmpdir} from 'node:os'
import {join} from 'node:path'
test('abnormal exits are local metadata only, clean exits leave nothing',async t=>{
  const root=await mkdtemp(join(tmpdir(),'elon-watch-'))
  t.after(()=>rm(root,{recursive:true,force:true}))
  assert.equal(await watch(process.execPath,['-e','process.exit(0)'],root),0)
  assert.deepEqual(await readdir(root),[])
  assert.equal(await watch(process.execPath,['-e',"throw Error('SYNTHETIC_PRIVATE_TEXT')"],root),1)
  assert.equal(await watch(join(root,'missing.exe'),[],root),1)
  const dir=join(root,'diagnostics')
  const files=await readdir(dir)
  assert.equal(files.length,2)
  const reports=await Promise.all(files.map(async f=>JSON.parse(await readFile(join(dir,f),'utf8'))))
  assert.deepEqual(reports.map(r=>r.kind).sort(),['launch-failed','nonzero-exit'])
  for(const r of reports){
    assert.deepEqual(Object.keys(r).sort(),['at','code','format','kind'])
    assert.ok(!JSON.stringify(r).includes('SYNTHETIC_PRIVATE_TEXT'))
  }
})
