import { execFileSync } from 'node:child_process'
import { readFileSync } from 'node:fs'

const [orders, good] = process.argv.slice(2)
const found = JSON.parse(execFileSync(process.execPath, ['scripts/total.mjs', orders], { encoding: 'utf8' }))
const wanted = JSON.parse(readFileSync(good, 'utf8'))
const wrong = [...new Set([...Object.keys(wanted), ...Object.keys(found)])].filter(key => wanted[key] !== found[key])
for (const key of wrong) console.log(`${key}: ${found[key] ?? 'missing'}, and it should be ${wanted[key] ?? 'absent'}`)
if (wrong.length === 0) console.log('Every total is right.')
process.exit(wrong.length === 0 ? 0 : 1)
