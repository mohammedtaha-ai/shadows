import { expect, it } from 'vitest'
import { analyze, exercise, verifyReport, recommend } from './behavior'
import { isDeepStrictEqual } from 'node:util'

it('checks JSON equality in both directions, including distinct objects and reordered fields',()=>{
 for(const source of [
   'module.exports = function equal(a,b){return Object.keys(a).every(k=>equal(a[k],b[k]))}',
   'function dequal(x,y) {return Object.keys(x).every(k=>dequal(x[k],y[k]))} exports.dequal = dequal',
 ]){
   expect(recommend(source)).toBe('json-equality')
 }
 expect(recommend('function equal(x,y) {return true}')).toBeUndefined()
 expect(recommend('module.exports = function equal(a,b){return a===b}')).toBeUndefined()
 expect(recommend('module.exports = function equal(a,b){return Object.keys(a).length===Object.keys(b).length}')).toBeUndefined()
 const reference=exercise('json-equality',input=>{
   const [a,b]=JSON.parse(String(input))
   return isDeepStrictEqual(a,b)
 })
 expect(analyze(reference)).toMatchObject({mismatches:0,errors:0})
 expect(reference.length).toBeGreaterThan(100)
 for(const broken of [()=>true,()=>false,()=>1,()=>undefined]){
   const result=analyze(exercise('json-equality',broken))
   expect(result.mismatches+result.errors).toBeGreaterThan(0)
 }
})
it('checks new contracts without silently counting an unsupported output as success',()=>{
 for(const [contract,signature] of [
   ['url','module.exports = encodeUrl'],
   ['html','module.exports = escapeHtml'],
   ['duration','export default function parseMilliseconds(x){}'],
   ['path','module.exports = posix; parse: function parse(path) {}'],
 ] as const){
   expect(recommend(signature)).toBe(contract)
   const results=analyze(exercise(contract,()=>undefined))
   expect(results.total).toBeGreaterThan(20)
   expect(results.errors).toBe(results.total)
 }
 expect(analyze(exercise('url',x=>String(x))).mismatches).toBeGreaterThan(0)
 const truncated=exercise('url',x=>String(x)).filter(row=>row.actual==='/%A')
 expect(truncated).toEqual([{actual:'/%A',expected:'/%25A'}])
 expect(analyze(exercise('html',x=>String(x).replaceAll('&','&amp;'))).mismatches).toBe(0)
 expect(analyze(exercise('duration',x=>String(x))).mismatches).toBe(0)
 const rounded=exercise('duration',x=>Number(x)*1e6%1000!==0?'unexpected fraction':String(x))
 expect(analyze(rounded).mismatches).toBeGreaterThan(0)
 expect(analyze(exercise('path',()=> 'inconsistent')).mismatches).toBeGreaterThan(0)
})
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
 const changed=rows.map((row,i)=>i===0?{...row,actual:'arbitrary untrusted string'}:row)
 const mismatch=await run({rows:changed})
 expect(mismatch.inputs).toEqual(['"person"'])
 expect(JSON.stringify(mismatch)).not.toContain('untrusted')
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
it('recognizes independent export contracts and exercises positive controls',()=>{
 const checks=[
   ['capital','export function capitalCase(input){}',(x:string)=>x.toUpperCase()],
   ['literal','function createDedent(){};module.exports = exports.default;', (x:string)=>'left'+x+'right'],
   ['css-text','function declarations(){}; var VALUE_REGEX; module.exports = index;', (x:string)=>'"'+x+'"'],
   ['position','C.prototype.indexForLocation = fn; C.prototype.locationForIndex = fn;',()=> 'consistent'],
   ['final-eol','export default function stripFinalNewline(input){}',(x:string)=>x.replace(/\r?\n$/,'')],
   ['occurrences','export function ccount(value, character){}',(x:string)=>String(x.split('a').length-1)]
 ] as const
 for(const [family,signature,good] of checks){
   expect(recommend(signature)).toBe(family)
   const result=analyze(exercise(family,x=>good(String(x))))
   expect(result.total).toBeGreaterThan(3)
   expect(result.errors+result.mismatches).toBe(0)
   expect(analyze(exercise(family,()=> 'wrong')).mismatches).toBeGreaterThan(0)
 }
 expect(recommend(checks[0][1]+checks[3][1])).toBeUndefined()
})
it('checks separators, suffix bounds and fragmented event streams with controls',()=>{
 for(const [family,signature,good] of [
   ['svg-box',"module.exports = {calculate}; function parseViewbox(){}; const attribute='viewBox'",()=> '32x18'],
   ['suffix-range','module.exports = rangeParser; function rangeParser(size, str) {}',(n:number|string)=>Math.max(0,8-Number(n))+'-7'],
   ['events','function createParser(config){}; export { createParser }; const onEvent = fn;',()=> 'first\nمرحبا🙂']
 ] as const){
   expect(recommend(signature)).toBe(family)
   const result=analyze(exercise(family,good))
   expect(result.total).toBeGreaterThan(4)
   expect(result.errors+result.mismatches).toBe(0)
   expect(analyze(exercise(family,()=> 'incorrect')).mismatches).toBe(result.total)
   expect(analyze(exercise(family,()=>{throw Error()})).errors).toBe(result.total)
 }
})
