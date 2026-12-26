// Read only the two local files explicitly chosen by the reviewer. Never follow references in either file.
import { readFileSync, lstatSync } from 'node:fs'
import { evidenceGate } from './hakim-trial.mjs'

function read(file) {
  const stat = lstatSync(file)
  if (!stat.isFile() || stat.size > 524288) throw Error()
  const data = JSON.parse(readFileSync(file,'utf8').replace(/^\uFEFF/,''))
  if (!data || Array.isArray(data) || typeof data !== 'object') throw Error()
  return data
}

try {
  if (process.argv.length !== 4) throw Error()
  const [plan,receipt] = process.argv.slice(2).map(read)
  if (receipt.format !== 'elon-evidence/v1') throw Error()
  const result = evidenceGate(plan,receipt)
  console.log(JSON.stringify({...result,authority:'personal',referencesVerified:false},null,2))
  if (result.errors.length) process.exitCode = 1
} catch {
  console.error('Invalid input. Expected a local plan and an Elon evidence export. Review blocked.')
  process.exitCode = 2
}
