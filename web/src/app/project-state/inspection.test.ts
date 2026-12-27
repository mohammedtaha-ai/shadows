import { expect, test } from 'vitest'
import { inspectSources } from './inspection'
test('keeps documented catch blocks separate and does not treat string searches as a missing feature',()=>{
 const text="const x=files.filter(f=>f.includes('UnimplementedError('));\ntry { save() } catch {\n // already reported upstream\n}\ntry { load() } catch {}"
 const leads=inspectSources([{path:'read.ts',text}])
 expect(leads.map(l=>[l.kind,l.refs])).toEqual([['errors',['read.ts:5']],['documented-catch',['read.ts:2']]])
})
test('ignores comments and Rust fixtures quoting Dart or JavaScript without hiding real code',()=>{
 const text='fromGregorian(d, dayOffset: n); value: day.toGregorian(),'
 const examples=[
  {path:'example.dart',text:'/// try {} catch {}\n// onPressed: () {}'},
  {path:'audit.rs',text:'report.check("x", "'+text+' catch (_) {} UnimplementedError(")'},
  {path:'example.ts',text:'// catch {}'},
 ]
 expect(inspectSources(examples)).toEqual([])
 expect(inspectSources([{path:'active.ts',text:'try { run() } catch {}'}])[0].kind).toBe('errors')
 expect(inspectSources([{path:'real.rs',text:'fn f(){todo!()}'}])[0].kind).toBe('stub')
})
test('finds local calendar labels that can skip yesterday on a short day',()=>{
 const text="final today = DateTime(now.year, now.month, now.day);\nfinal age = today.difference(day).inDays;\nif (age == 1) return 'أمس';"
 const files=[{path:'local.dart',text},{path:'utc.dart',text:text.replace('DateTime(', 'DateTime.utc(')},
   {path:'elapsed.dart',text:text.replace('أمس','hours')},{path:'notes.ts',text}]
 expect(inspectSources(files).find(x=>x.kind==='calendar-days')?.refs).toEqual(['local.dart:2'])
})

test('test doubles cannot hide production stubs or count as runtime wiring',()=>{
 const app={path:'src/store.dart',text:"final ledger = Provider<Store>((ref) => throw UnimplementedError('inject me'));"}
 const mocks=['__tests__/one.tsx','packages/shop/test/widget.dart','app\\tests\\two.rs','a_test.dart','a.spec.jsx']
   .map(path=>({path,text:'ledger.overrideWithValue(fake); throw UnimplementedError(); todo!();'}))
 const leads=inspectSources([...mocks,app,{path:'ui/real.tsx',text:'onClick={()=>{}}'}])
 expect(leads.find(l=>l.kind==='binding')).toBeUndefined()
 expect(leads.find(l=>l.kind==='stub')?.refs).toEqual(['src/store.dart:1','ui/real.tsx:1'])
})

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
 expect(signals("return x.split('')\n // convert individual characters\n .reduce(convert, '')")).toContain('unicode')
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
