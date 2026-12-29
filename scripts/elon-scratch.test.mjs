import assert from 'node:assert/strict'
import fs from 'node:fs'
import os from 'node:os'
import path from 'node:path'
import {spawn} from 'node:child_process'
import {once} from 'node:events'
import {setTimeout as delay} from 'node:timers/promises'
import {createRequire} from 'node:module'
import {gunzipSync} from 'node:zlib'
import test from 'node:test'

function fixture(t) {
  const root = fs.mkdtempSync(path.join(os.tmpdir(),'elon-check-'))
  t.after(()=>fs.rmSync(root,{recursive:true,force:true}))
  const folder=path.join(root,'scripts')
  fs.mkdirSync(folder)
  for (const n of ['elon-scratch.cjs','elon-recovery.cjs']) {
    fs.copyFileSync(new URL(n,import.meta.url),path.join(folder,n))
  }
  const main=path.join(folder,'elon-scratch.cjs')
  const {run}=createRequire(import.meta.url)(main)
  const keep=process.env.ELON_KEEP_TEMP
  delete process.env.ELON_KEEP_TEMP
  t.after(()=>{if(keep!==undefined) process.env.ELON_KEEP_TEMP=keep; else delete process.env.ELON_KEEP_TEMP})
  const base=path.join(root,'target','tmp')
  const records=path.join(root,'target','elon-runs')
  const ok=()=>run([[process.execPath,'-e','process.exit(0)']])
  return {root,main,run,ok,base,records}
}
const child = String.raw`
const fs=require('node:fs'),path=require('node:path')
const dir=require('node:os').tmpdir()
fs.mkdirSync(path.join(dir,'.tmpABC'))
const data=Buffer.alloc(131072)
data.write('SQLite format 3\0')
fs.writeFileSync(path.join(dir,'.tmpABC','test.db'),data)
fs.writeFileSync(path.join(dir,'note.txt'),'important')
fs.writeFileSync(path.join(dir,'personal.db'),data)
fs.writeFileSync(path.join(dir,'fake.tmp'),'unknown')
`
function fixtureFile(base) { return path.join(base,'.tmpABC','test.db') }
function check(dir) {
  assert.equal(fs.readFileSync(path.join(dir,'note.txt'),'utf8'),'important')
  assert.equal(fs.readFileSync(path.join(dir,'fake.tmp'),'utf8'),'unknown')
  const db=fixtureFile(dir)
  assert.ok(!fs.existsSync(db))
  assert.deepEqual(gunzipSync(fs.readFileSync(db+'.gz')),fs.readFileSync(path.join(dir,'personal.db')))
}
test('failure preserves evidence, skips subsequent commands and does not leak arguments',async t=>{
  const {root,base,records,run,ok}=fixture(t)
  const flag=path.join(root,'unexpected')
  const code=await run([[process.execPath,'-e',child+'process.exit(17)','secret-sentinel'],
    [process.execPath,'-e',"require('fs').writeFileSync(process.argv[1],'bad')",flag]])
  assert.equal(code,17)
  assert.ok(!fs.existsSync(flag))
  const [name]=fs.readdirSync(base)
  const dir=path.join(base,name)
  check(dir)
  const report=fs.readFileSync(path.join(records,name+'.json'),'utf8')
  assert.ok(!report.includes('secret-sentinel'))
  assert.equal(JSON.parse(report).code,17)
  assert.equal(await ok(),0)
  assert.deepEqual(fs.readdirSync(base),[name])
  check(dir)
})
test('explicit keep and unrelated directories survive',async t=>{
  const {run,base,ok}=fixture(t)
  process.env.ELON_KEEP_TEMP='1'
  await run([[process.execPath,'-e',child]])
  const [name]=fs.readdirSync(base)
  const other=path.join(base,'el-000000')
  fs.mkdirSync(other)
  delete process.env.ELON_KEEP_TEMP
  await ok()
  assert.ok(fs.existsSync(other))
  assert.ok(fs.existsSync(fixtureFile(path.join(base,name))))
})
test('failure skips a linked folder and never removes its destination',async t=>{
  const {root,run}=fixture(t)
  const foreign=path.join(root,'outside')
  fs.mkdirSync(foreign)
  fs.writeFileSync(path.join(foreign,'proof'),'important')
  const script=child+"fs.symlinkSync(process.argv[1],path.join(dir,'link'),'junction');process.exit(9)"
  assert.equal(await run([[process.execPath,'-e',script,foreign]]),9)
  assert.equal(fs.readFileSync(path.join(foreign,'proof'),'utf8'),'important')
})
test('recovery after a killed launcher waits for child exit and a quiet period',async t=>{
  const {root,base,records,main,ok}=fixture(t)
  const ready=path.join(root,'ready')
  const script=child+"fs.writeFileSync(process.argv[1],'ready');setTimeout(()=>{},2500)"
  const launcher=spawn(process.execPath,['-e',
    'require(process.argv[1]).run([[process.execPath,"-e",process.argv[2],process.argv[3]]])',
    main,script,ready],{stdio:'ignore'})
  const done=once(launcher,'exit')
  t.after(()=>{ if(launcher.exitCode===null && !launcher.killed) launcher.kill() })
  for(let i=0;i<100 && !fs.existsSync(ready);i++) await delay(50)
  assert.ok(fs.existsSync(ready))
  const [name]=fs.readdirSync(base)
  const dir=path.join(base,name)
  const record=path.join(records,name+'.json')
  const rec=JSON.parse(fs.readFileSync(record,'utf8'))
  assert.equal(rec.owner,launcher.pid)
  assert.ok(rec.child>0)
  const then=new Date(Date.now()-2*86400000)
  fs.writeFileSync(record,JSON.stringify({...rec,started:+then}))
  fs.utimesSync(record,then,then)
  for(const item of fs.readdirSync(dir,{recursive:true})){
    fs.utimesSync(path.join(dir,item),then,then)
  }
  fs.utimesSync(dir,then,then)
  await ok()
  assert.ok(fs.existsSync(fixtureFile(dir)))
  launcher.kill('SIGKILL')
  await done
  // On Windows a killed parent may take its children with it. Model a live
  // child explicitly using this still-running process.
  fs.writeFileSync(record,JSON.stringify({...rec,child:process.pid,started:+then}))
  fs.utimesSync(record,then,then)
  await ok()
  assert.ok(fs.existsSync(fixtureFile(dir)))
  await delay(2700)
  fs.writeFileSync(record,JSON.stringify({...rec,started:+then}))
  fs.utimesSync(record,then,then)
  fs.utimesSync(dir,new Date(),new Date())
  await ok()
  assert.ok(fs.existsSync(fixtureFile(dir)))
  fs.utimesSync(dir,then,then)
  await ok()
  check(dir)
  assert.equal(JSON.parse(fs.readFileSync(record,'utf8')).state,'interrupted')
})
test('crashed job discards only recognized compile cache and keeps its failure report',async t=>{
  const {run,base,records}=fixture(t)
  const script=child+String.raw`
const cache=path.join(dir,'node-compile-cache','v24.22.3-x64-964aae3f')
fs.mkdirSync(cache,{recursive:true})
const data2=Buffer.alloc(1024)
data2.writeUInt32LE(0x8adfdbb2,0)
data2.writeUInt32LE(1004,8)
fs.writeFileSync(path.join(cache,'712488c2'),data2)
fs.writeFileSync(path.join(cache,'712488c3'),'not a cache')
process.kill(process.pid,'SIGKILL')
`
  assert.notEqual(await run([[process.execPath,'-e',script]]),0)
  const [name]=fs.readdirSync(base)
  const dir=path.join(base,name)
  check(dir)
  const rec=JSON.parse(fs.readFileSync(path.join(records,name+'.json'),'utf8'))
  assert.equal(rec.state,'failed')
  assert.equal(rec.caches,1)
  assert.equal(fs.readFileSync(path.join(dir,'node-compile-cache','v24.22.3-x64-964aae3f','712488c3'),'utf8'),'not a cache')
})
