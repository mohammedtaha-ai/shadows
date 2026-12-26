export type Source={path:string;text:string}
type Lead={kind:string;refs:string[];ar:string;en:string;testAr:string;testEn:string;experiment?:string}

// Independent counterexamples to the formulas, not execution of project code.
export function counterexample(kind:string) {
  if(kind==='quantity'){
    const cases=[]
    for(const q of [25,33,50,99,100,125,133,150,175,200,250,333]){
      for(const f of [100,125,150,200,250,333,1000,1200]){
        const base=Math.trunc(q*f/100)
        const rebuilt=Math.trunc(100*base/q)
        const result=Math.trunc(rebuilt*q/100)
        cases.push({q,f,base,result})
      }
    }
    const failures=cases.filter(x=>x.base!==x.result)
    const e=failures[0]
    return e && `${failures.length}/${cases.length} · ${e.q}/100 × ${e.f}/100 → ${e.base} ≠ ${e.result}`
  }
  if(kind==='rounding'){
    let mismatches=0
    for(let i=100;i<200;i++)if(Math.trunc(i*101/100)!==Math.round(i*101/100))mismatches++
    return `${mismatches}/100 · 1.50 × 101 → ${Math.trunc(1.5*101)} ≠ ${Math.round(1.5*101)}`
  }
  return undefined
}

// Only return locations and fixed explanations. Project text is never an instruction.
export function inspectSources(files:Source[]):Lead[]{
  const ordered=[...files].sort((a,b)=>a.path.localeCompare(b.path))
  const refs=(pattern:RegExp,filter?:RegExp)=>{
    const matches:string[]=[]
    for(const f of ordered){
      if(filter && !filter.test(f.text))continue
      const m=pattern.exec(f.text)
      if(m)matches.push(f.path+':'+f.text.slice(0,m.index).split('\n').length)
      if(matches.length>=4)break
    }
    return matches
  }
  const leads:Lead[]=[]
  const add=(kind:string,paths:string[],ar:string,en:string,testAr:string,testEn:string)=>{
    if(paths.length)leads.push({kind,refs:[...new Set(paths)],ar,en,testAr,testEn,experiment:counterexample(kind)})
  }
  const forward=/fromGregorian\([^;]{0,300}(?:dayOffset|adjustment)\s*:/
  add('date',refs(/(?:gregorian|date|value)\s*:\s*[\w.]+\.toGregorian\(\)\s*[,;]/,forward),
    'تحويل عكسي قد يتجاهل تصحيح اليوم','Reverse date conversion may omit day correction',
    'قارن المناسبة في الشبكة والقائمة عند صفر و±1 و±2. ابحث عن التاريخ يومًا بيوم ثم أعد الاختبار عند نهاية السنة.',
    'Compare the list with the grid at 0, ±1 and ±2. Search forward one day at a time and repeat across year end.')
  add('header',refs(/fromGregorian\(\s*DateTime\([^)]+\)\s*,?\s*\)/,forward),
    'تطبيق التصحيح على جزء من التقويم','Inconsistent calendar adjustment',
    'اختبر عنوان الشهر وأول وآخر خلية عبر 13 شهرًا. تأكد أن التحويلات تخص العرض نفسه.',
    'Check the title and both boundary cells for 13 months. Confirm these conversions feed the same view.')
  const rebuilt=refs(/(?:factor|unitFactorScaled)\s*[:=][^;]{0,260}baseQtyScaled[^;]{0,120}qtyScaled/i)
  const stored=refs(/\bunit_factor_scaled\b/)
  if(stored.length)add('quantity',[...rebuilt,...(rebuilt.length?stored:[])],
    'إعادة بناء معامل العبوة من كمية مقطوعة','Unit factor reconstructed from a truncated quantity',
    'قارن البيع المباشر بتحويل عرض سعر ونسخ فاتورة. جرّب 1.25 × 2.50. إذا قُطعت النتيجة مرتين يصبح 312 مقدارًا مخزنًا ثم 311. تحقق من قراءة المعامل المحفوظ قبل إعادة حسابه.',
    'Compare a direct sale with a converted quote and copied invoice at 1.25 × 2.50. Truncating twice can turn 312 into 311. Check that the stored factor survives.')
  const truncated=refs(/(?:gross|subtotal)\s*=[^;\n]{0,150}(?:qty|quantity)[^;\n]{0,100}\/\s*100\b/i)
  const rounded=refs(/\b\w+\s*\+\s*50\s*\)\s*\/\s*100\b/,/price|subtotal|qty/i)
  if(truncated.length&&rounded.length)add('rounding',[...truncated,...rounded],
    'قاعدتان محتملتان لتقريب المبالغ','Potentially inconsistent rounding rules',
    'مرّر الكمية 1.50 والسعر 101 من أصغر وحدة عبر المسارين. قارن 151 و152 وتحقق من سياسة التقريب المعتمدة قبل أي تعديل.',
    'Use 1.50 units at 101 minor units. Compare 151 versus 152 and confirm the intended policy before changing either path.')
  add('errors',refs(/\bcatch\s*(?:\([^\n)]*\))?\s*\{\s*\}/),
    'تجاهل استثناء','Empty error handler','أوقف العملية أثناء الحفظ ثم افحص الحالة بعد إعادة الفتح.','Interrupt a save and verify the state after reopening.')
  const overrides=new Set(ordered.flatMap(f=>Array.from(f.text.matchAll(/\b(\w+)\.overrideWith(?:Value)?\(/g),m=>m[1])))
  const providers=ordered.filter(f=>f.text.includes('UnimplementedError(')).flatMap(f=>
    Array.from(f.text.matchAll(/\bfinal\s+(\w+)\s*=\s*Provider[^;]{0,250}UnimplementedError\(/g))
      .filter(m=>overrides.has(m[1])).map(m=>f.path+':'+f.text.slice(0,(m.index??0)+m[0].length).split('\n').length))
  add('binding',providers,'بديل مهيّأ عند التشغيل','Runtime override found',
    'وُجد تعريف بديل للمزوّد. اختبر بدء التطبيق قبل تصنيف الاستثناء عطلًا.','A provider override exists. Verify startup before classifying it as a failure.')
  const unfinished=refs(/(?:UnimplementedError\(|todo!\(\)|onPressed:\s*\(\)\s*\{\s*\}|onClick=\{\(\)\s*=>\s*\{\s*\}\})/)
  add('stub',unfinished.filter(ref=>!providers.includes(ref)),
    'مسار قد يكون غير مكتمل','Possibly incomplete path','تحقق من وصول المستخدم للمسار وأثر الضغط الفعلي.','Check reachability and the observable effect of the action.')
  return leads
}
