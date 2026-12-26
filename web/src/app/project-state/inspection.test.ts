import { expect, test } from 'vitest'
import { inspectSources } from './inspection'

test('a configured runtime override needs a startup check, not an unfinished feature label',()=>{
 const binding={path:'provider.dart',text:"final ledger = Provider<Store>(\n (ref) => throw UnimplementedError('inject me'));"}
 expect(inspectSources([binding])[0].kind).toBe('stub')
 expect(inspectSources([binding,{path:'main.dart',text:'ledger.overrideWithValue(live)'}]).map(x=>x.kind)).toEqual(['binding'])
})

test('locates the reverse conversion and mixed month boundaries without exporting source text',()=>{
 const source={path:'dates.dart',text:'// do not export\nfromGregorian(day, dayOffset: n);\ndate: h.toGregorian(),\nfromGregorian(DateTime(y,m,1));'}
 const leads=inspectSources([source])
 expect(leads.map(l=>l.kind)).toEqual(['date','header'])
 expect(JSON.stringify(leads)).not.toContain('do not export')
 expect(leads[0].refs).toEqual(['dates.dart:3'])
 expect(inspectSources([{...source,text:'fromGregorian(day, dayOffset:n);\ndate: corrected(h,n),\nfromGregorian(DateTime(y,m,1), dayOffset:n);'}])).toEqual([])
})

test('links the stored factor and reconstruction and removes the lead when the factor survives',()=>{
 const stored={path:'db.rs',text:'unit_factor_scaled INTEGER'}
 const view={path:'view.dart',text:'unitFactorScaled: scaled(l.baseQtyScaled,100,l.qtyScaled),'}
 const [lead]=inspectSources([stored,view])
 expect(lead.kind).toBe('quantity')
 expect(lead.refs).toHaveLength(2)
 expect(lead.experiment).toContain('28/96')
 expect(inspectSources([stored,{...view,text:'unitFactorScaled: l.unitFactorScaled,'}])).toEqual([])
})
test('compares competing arithmetic paths and distinguishes a single rounding policy',()=>{
 const a={path:'a.rs',text:'let gross = product(qty,price) / 100;'}
 const b={path:'b.rs',text:'let qty = (n + 50) / 100;'}
 expect(inspectSources([a,b])[0].experiment).toContain('50/100')
 expect(inspectSources([a])).toEqual([])
 expect(inspectSources([])).toEqual([])
})
test('probes JS transformations at precision, sign, locale and Unicode boundaries',()=>{
 const signals=(text:string,path='transform.ts')=>inspectSources([{path,text}]).map(x=>x.kind)
 expect(signals('Math.trunc(value * 100) / 100')).toContain('precision')
 expect(signals('Math.floor(cost * Math.pow(10, places)) / scale')).toContain('precision')
 expect(signals('Math.floor(n / 100)')).toEqual([])
 expect(signals('const n=Math.abs(Number(s)) * scale; return n / target')).toContain('range')
 expect(signals('const n=Math.abs(Number(s)) * (scale/target); return n')).toEqual([])
 expect(signals("const a = Math.abs(Number(y)); return a * (s[0] === '-' ? -1 : 1)")).toContain('sign')
 expect(signals("return Math.abs(Number(y)) * (s.trim()[0] === '-' ? -1 : 1)")).toEqual([])
 expect(signals("return x.normalize().split('').map(replace)")).toContain('unicode')
 expect(signals("return Array.from(x.normalize()).map(replace)")).toEqual([])
 expect(signals("return x.split(',').map(replace)")).toEqual([])
 expect(signals("if (x === 0) return '0'; return x.toFixed(2)")).toContain('zero')
 expect(signals("if (x === 0) return x.toFixed(2)")).toEqual([])
 expect(signals("if (locale || settings) return a.toLocaleString(undefined, settings)")).toContain('locale')
 expect(signals("if (locale) return a.toLocaleString(undefined, settings)")).toEqual([])
 expect(signals("if (locale || list) { return explicit() } else if (locale) { return n.toLocaleString(undefined, settings) }")).toEqual([])
 expect(signals("// Math.trunc(value * 100) / 100")).toEqual([])
 expect(signals("Math.trunc(value * 100) / 100",'sample.md')).toEqual([])
})
