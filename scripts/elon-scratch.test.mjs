import assert from 'node:assert/strict'
import fs from 'node:fs'
import os from 'node:os'
import path from 'node:path'
import test from 'node:test'
import runner from './elon-scratch.cjs'

test('successful work cleans its own files and preserves adjacent evidence', t => {
  const parent = fs.mkdtempSync(path.join(os.tmpdir(), 'elon-check-'))
  t.after(() => fs.rmSync(parent, {recursive:true, force:true}))
  const log = path.join(parent, 'seen')
  const original = process.env.ELON_KEEP_TEMP
  delete process.env.ELON_KEEP_TEMP
  t.after(() => {
    if (original !== undefined) process.env.ELON_KEEP_TEMP = original
  })
  const job = code => [process.execPath, '-e', [
    "const fs=require('node:fs'),path=require('node:path'),dir=require('node:os').tmpdir()",
    "fs.writeFileSync(path.join(dir,'evidence.txt'),'sample')",
    "fs.appendFileSync(process.argv[1],dir+'\\n')",
    'process.exit('+code+')',
  ].join(';'), log]
  assert.equal(runner.run([job(17), job(0)]), 17)
  const failed = fs.readFileSync(log, 'utf8').trim()
  assert.match(path.basename(failed), /^el-[a-zA-Z0-9]{6}$/)
  assert.equal(path.dirname(failed), fs.realpathSync('target/tmp'))
  t.after(() => {
    fs.unlinkSync(path.join(failed,'evidence.txt'))
    fs.rmdirSync(failed)
  })
  assert.equal(runner.run([job(0)]), 0)
  const seen = fs.readFileSync(log,'utf8').trim().split('\n')
  assert.equal(seen.length,2)
  assert.notEqual(failed,seen[1])
  assert.equal(fs.existsSync(seen[1]),false)
  assert.equal(fs.readFileSync(path.join(failed,'evidence.txt'),'utf8'),'sample')
})
