import { expect, it } from 'vitest'
import { analyze, exercise, verifyReport, recommend } from './behavior'
it('abstains on ambiguous or unknown contracts',()=>{
 expect(recommend('export function trimLines(x){}')).toBe('lines')
 expect(recommend('export function trimLines(x){}; a.singular=x; a.plural=y')).toBeUndefined()
 expect(recommend('Math.round(x)')).toBeUndefined()
})
it('binds a complete probe to the adjacent source and rejects forged expectations',async()=>{
 const rows=exercise('stable',v=>v)
 const report={format:'elon-checks/v1',source:'sample.js',family:'stable',digest:'ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad',rows}
 const run=(diff:object,source='abc')=>verifyReport('sub/test.elon-checks.json',JSON.stringify({...report,...diff}),new Map([['sub/sample.js',source]]))
 expect((await run({})).total).toBe(72)
 for(const change of [{source:'../sample.js'},{rows:rows.slice(1)},{family:'?'},
   {rows:[{expected:'x',actual:'x'},...rows.slice(1)]},{format:'v2'}])await expect(run(change)).rejects.toThrow()
 await expect(run({},'updated')).rejects.toThrow()
})

it('finds disagreement with a displayed quantity without a known bad input',()=>{
 const rows=exercise('count',(x)=>Math.round(Number(x)/1000)+' '+(Math.abs(Number(x))>=1500?'seconds':'second'))
 const result=analyze(rows)
 expect(result.mismatches).toBeGreaterThan(0)
 expect(analyze(exercise('count',x=>Math.round(Number(x)/1000)+' '+(Math.abs(Math.round(Number(x)/1000))===1?'second':'seconds'))).mismatches).toBe(0)
})
it('checks stability, equivalent forms and redundant padding',()=>{
 expect(analyze(exercise('stable',x=>String(x))).mismatches).toBe(0)
 expect(analyze(exercise('stable',x=>String(x)+'x')).mismatches).toBeGreaterThan(0)
 expect(analyze(exercise('decimal',x=>String(Number((Number(x)/1024).toFixed(6)))+'KB')).mismatches).toBe(0)
 expect(analyze(exercise('decimal',x=>(Number(x)/1024).toFixed(6)+'KB')).mismatches).toBeGreaterThan(0)
 expect(analyze(exercise('numeric',x=>typeof x==='number')).mismatches).toBeGreaterThan(0)
 expect(analyze(exercise('lines',x=>String(x))).mismatches).toBeGreaterThan(0)
})
it('rejects empty or incomplete data, counts exceptions and never echoes project strings',()=>{
 for(const bad of [null,[],[{}],Array(3000).fill({}),[{expected:null,actual:1}]])expect(()=>analyze(bad)).toThrow()
 const result=analyze(exercise('stable',()=>{throw Error('private')}))
 expect(result.errors).toBeGreaterThan(0)
 expect(JSON.stringify(result)).not.toContain('private')
})
