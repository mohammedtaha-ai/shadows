// The verdict on a saved candidate against its baseline, without running the matrix again:
// node web/performance/acceptance.mjs <candidate.json> <baseline.json>
// Exits 1 when the candidate is refused. The rules are `compare` and `REQUIRED` in measure.mjs.
import { readFileSync } from 'node:fs'

import { compare, REQUIRED } from './measure.mjs'

const [candidatePath, baselinePath] = process.argv.slice(2)
if (!candidatePath || !baselinePath) {
  console.error('usage: acceptance.mjs <candidate.json> <baseline.json>')
  process.exit(2)
}
const candidate = JSON.parse(readFileSync(candidatePath, 'utf8'))
const baseline = JSON.parse(readFileSync(baselinePath, 'utf8'))
const answer = compare(baseline, candidate)
for (const name of Object.keys(REQUIRED)) console.log(`${name}: ${candidate.acceptance?.[name] ?? 'missing'}`)
for (const failure of answer.failures) console.log(`FAIL ${failure}`)
for (const regression of answer.regressions) console.log(`SLOWER ${regression}`)
console.log(answer.passed ? 'accepted' : 'refused')
process.exitCode = answer.passed ? 0 : 1
