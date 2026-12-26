// Only open paths explicitly supplied by the reviewer. Never follow embedded references.
import { readFileSync, lstatSync } from 'node:fs'
import { createHash } from 'node:crypto'
import { basename } from 'node:path'
import { evidenceGate } from './hakim-trial.mjs'

function read(file) {
  const stat = lstatSync(file)
  if (!stat.isFile() || stat.size > 524288) throw Error()
  const data = JSON.parse(readFileSync(file,'utf8').replace(/^\uFEFF/,''))
  if (!data || Array.isArray(data) || typeof data !== 'object') throw Error()
  return data
}

try {
  if (![4,7].includes(process.argv.length)) throw Error()
  const [plan,receipt] = process.argv.slice(2,4).map(read)
  const files=process.argv.slice(4)
  if (receipt.format !== 'elon-evidence/v1') throw Error()
  const result = evidenceGate(plan,receipt)
  let referencesVerified=false
  if (files.length || Object.hasOwn(plan,'digests')) {
    const hashes=new Set()
    for (const [i,key] of ['before','after','controls'].entries()) {
      const file=files[i]
      if (!file || basename(file)!==receipt[key] || !/^[a-f0-9]{64}$/.test(plan.digests?.[key])) throw Error()
      const stat=lstatSync(file)
      if (!stat.isFile() || stat.nlink!==1 || !stat.size || stat.size>8*1024*1024) throw Error()
      const digest=createHash('sha256').update(readFileSync(file)).digest('hex')
      if (digest!==plan.digests[key] || hashes.has(digest)) throw Error()
      hashes.add(digest)
    }
    referencesVerified=true
  }
  console.log(JSON.stringify({...result,authority:'personal',referencesVerified},null,2))
  if (result.errors.length) process.exitCode = 1
} catch {
  console.error('Review blocked. Check the plan, export and any required before, after and control files.')
  process.exitCode = 2
}
