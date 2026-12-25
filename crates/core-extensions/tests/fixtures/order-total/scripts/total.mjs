import { readFileSync } from 'node:fs'

const [, ...rows] = readFileSync(process.argv[2], 'utf8').trim().split(/\r?\n/)
const cents = {}
for (const row of rows) {
  const [, kind, currency, amount] = row.split(',')
  const sign = kind === 'refund' ? -1 : 1
  cents[currency] = (cents[currency] ?? 0) + sign * Math.round(Number(amount) * 100)
}
const totals = Object.keys(cents).sort().map(currency => [currency, (cents[currency] / 100).toFixed(2)])
console.log(JSON.stringify(Object.fromEntries(totals)))
