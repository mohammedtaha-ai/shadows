// Check a local review receipt against a separately supplied scope and revision.
// No network or project execution, no release authorization.
import { readFileSync } from 'node:fs'
import { pathToFileURL } from 'node:url'

const catalog = readFileSync(new URL('../web/src/app/project-state/hakim-catalog.ts', import.meta.url), 'utf8')
export const ids = [...catalog.matchAll(/"id":\s*"([A-Z]\d{3})"/g)].map(m => m[1])
if (ids.length !== 332 || new Set(ids).size !== ids.length) throw Error('Check the current catalog')
const present = value => typeof value === 'string' && value.trim().length > 0
const instant = text => present(text) && /^\d{4}-\d\d-\d\dT\d\d:\d\d:\d\d\.\d{3}Z$/.test(text)
  && Number.isFinite(Date.parse(text)) && new Date(text).toISOString() === text
const sources = new Set(['Independent reviewer','Actual user','Automated check','Implementer'])
export function inspect(receipt, policy, now = Date.now()) {
  const issues = []
  const rows = new Map()
  const scope = JSON.stringify(policy.scope)
  if (!['elon-review/v1','hakim-review/v1'].includes(receipt.format) || receipt.authority !== 'personal' ||
      !Array.isArray(policy.scope) || policy.scope.length !== 2 || !present(policy.scope[0]) ||
      typeof policy.scope[1] !== 'string' || JSON.stringify(receipt.scope) !== scope ||
      !present(policy.revision) || receipt.revision !== policy.revision) throw Error('Scope or revision mismatch')
  const groups = {partial:'Partial',blockers:'Failed',exceptions:'Not applicable',stale:'Stale',unchecked:'Unchecked'}
  for (const row of receipt.entries) {
    if (!ids.includes(row.id) || rows.has(row.id)) throw Error('Unknown or duplicate criterion')
    rows.set(row.id,row)
    if (!present(row.ref) || /^synthetic-/i.test(row.ref.trim()) || !sources.has(row.source) ||
        !instant(row.time) || Date.parse(row.time)>now || row.revision !== policy.revision)
      issues.push([row.id,'invalid or unverified reference'])
    if (!['Verified','Partial','Failed','Not applicable'].includes(row.state)) issues.push([row.id,'invalid state'])
    if (row.state === 'Not applicable') {
      const waiver = policy.exceptions?.[row.id]
      if (!waiver || !present(waiver.owner) || !present(waiver.approver) ||
          waiver.owner.trim().toLowerCase() === waiver.approver.trim().toLowerCase() ||
          !present(waiver.approvalRef) || waiver.reason !== row.ref || !instant(waiver.expires) ||
          Date.parse(waiver.expires) <= now) issues.push([row.id,'missing or expired exception record'])
    }
  }
  for (const id of Object.keys(policy.exceptions ?? {}))
    if (rows.get(id)?.state !== 'Not applicable') issues.push([id,'unmatched exception'])
  for (const [group,state] of Object.entries(groups)) {
    const list = receipt[group]
    if (!Array.isArray(list) || list.length !== new Set(list).size ||
        list.some(id => !ids.includes(id) || (rows.get(id)?.state ?? (group === 'stale' ? 'Stale' : 'Unchecked')) !== state))
      throw Error('Inconsistent group ' + group)
  }
  for (const id of ids) {
    const state = rows.get(id)?.state ?? (receipt.stale.includes(id) ? 'Stale' : 'Unchecked')
    for (const [group,expected] of Object.entries(groups))
      if (receipt[group].includes(id) !== (expected === state)) throw Error('Inconsistent verdict ' + id)
    if (!['Verified','Not applicable'].includes(state)) issues.push([id,state])
  }
  return {releaseAuthorized:false, disposition:issues.length ? 'blocked' : 'requires human review', issues}
}
if (process.argv[1] && pathToFileURL(process.argv[1]).href === import.meta.url) {
  try {
    const [receipt,policy] = process.argv.slice(2).map(p=>JSON.parse(readFileSync(p,'utf8')))
    const result = inspect(receipt,policy)
    console.log(JSON.stringify(result,null,2))
    if (result.issues.length) process.exitCode = 1
  } catch {
    console.error('Invalid input, scope, revision or inconsistent receipt. Review blocked.')
    process.exitCode = 2
  }
}
