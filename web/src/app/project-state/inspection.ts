export type Source={path:string;text:string}
type Lead={kind:string;refs:string[];ar:string;en:string;testAr:string;testEn:string;experiment?:string}

// Independent counterexamples to the formulas, not execution of project code.
export function counterexample(kind:string) {
  if(kind==='calendar-days')return '23 h ÷ 24 h → 0 · 2025-03-09 → 2025-03-10 (America/New_York)'
  if(kind==='precision'){
    const cases=Array.from({length:999},(_,index)=>index+1)
    const errors=cases.filter(n=>Math.floor((n/100)*100)!==n)
    return errors.length+'/999 · 0.29 → '+Math.floor(0.29*100)/100
  }
  if(kind==='unicode')return '🚀 · UTF-16 '+ '🚀'.length+' ≠ '+Array.from('🚀').length+' code point'
  if(kind==='sign'){
    const signed=(s:string)=>Math.abs(Number(s))*(s[0]==='-'?-1:1)
    return '-2 → '+signed('-2')+' · ␣-2 → '+signed(' -2')
  }
  if(kind==='range'){
    const amount=1e305,scale=3600000
    return amount+' × '+scale+' ÷ '+scale+' → '+(amount*scale)/scale+' ≠ '+amount*(scale/scale)
  }
  if(kind==='locale'){
    const digits={minimumFractionDigits:2}
    return (1.5).toLocaleString('de-DE',digits)+' ≠ '+(1.5).toLocaleString('en-US',digits)
  }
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
  const ordered=files.map(f=>({
    // Keep a marker so an explained catch is not mistaken for a silent one.
    path:f.path,text:f.text.replace(/^[ \t]*\/\/[^\n]*/gm,'//'),
  })).sort((a,b)=>a.path.localeCompare(b.path))
  const refs=(pattern:RegExp,filter?:RegExp,extension?:RegExp,sources=ordered)=>{
    const matches:string[]=[]
    for(const f of sources){
      if(extension && !extension.test(f.path))continue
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
  // Bounded text probes, not a JS interpreter. Keep offsets stable for the displayed source lines.
  // A full-line comment between chained calls is whitespace to the expression rules.
  const js=ordered.filter(f=>/\.[cm]?[jt]sx?$/i.test(f.path))
    .map(f=>({path:f.path,text:f.text.replace(/^\/\/$/gm,'')}))
  const jsRefs=(pattern:RegExp,context?:RegExp)=>{
    const hits:string[]=[]
    for(const f of js){
      const m=pattern.exec(f.text)
      if(!m || (context && !context.test(f.text.slice(Math.max(0,m.index-700),m.index+700))))continue
      hits.push(f.path+':'+f.text.slice(0,m.index).split('\n').length)
      if(hits.length===4)break
    }
    return hits
  }
  add('precision',jsRefs(/\bMath\.(?:trunc|floor)\(\s*[\w.]+\s*\*\s*(?:10+\b|Math\.pow\(\s*10\s*,)[^;\n]{0,90}\)\s*\//),
    'اقتطاع كسور بعد الضرب','Decimal truncation after scaling',
    'مرّر قيمًا دقيقة بمنزلتين ثم أعد التنسيق. افحص ثباتها وعدم تقريب الكسور الزائدة للأعلى.',
    'Reformat exact hundredths and check stability. Confirm extra digits still truncate without rounding up.')
  add('sign',jsRefs(/\b\w+(?:\[\s*0\s*\]|\.charAt\(0\))\s*===?\s*['"]-['"]\s*\?\s*-1\b/,/\bMath\.abs\(/),
    'قراءة الإشارة من أول محرف فقط','Sign inferred from the first character',
    'إذا كان الفراغ مسموحًا فقارن قيمة سالبة قبل إضافة مسافة أو سطر وبعدهما. تحقق من الفواصل بين الكلمات.',
    'If whitespace is allowed, compare a negative input with and without leading spaces or newlines. Also test hyphens between words.')
  add('range',jsRefs(/Math\.abs\(\s*(?:Number|parseFloat)\([^()\n]{1,70}\)\s*\)\s*\*\s*[a-z_$]/i,/\breturn\b[^;\n]{0,140}\/\s*[\w(]/),
    'تحويل وسيط قد يتجاوز نطاق الأعداد','Intermediate conversion may overflow',
    'حوّل قيمة كبيرة بين وحدتين متطابقتين وقارنها بالأصل. افحص مجال القيم المسموح بها والنتائج غير المنتهية.',
    'Round-trip a large finite input in the same unit. Check permitted ranges and whether a nonfinite intermediate changes the answer.')
  add('unicode',jsRefs(/\.split\(\s*(?:''|"")\s*\)\s*\.(?:map|reduce|filter|forEach|reverse)\s*\(/),
    'معالجة النص بوحدات UTF-16','Text processed as UTF-16 units',
    'جرّب رمزًا خارج النطاق الأساسي في الاستبدال أو العكس وقارنه بحرف عادي. تحقّق من عقد الدالة قبل التعديل.',
    'Compare replacing or reversing a supplementary symbol with an ordinary letter. Check the function contract first.')
  add('zero',jsRefs(/\bif\s*\([^{}\n]{0,90}===?\s*0\s*\)\s*\{?\s*return\s*['"\x60]\s*0\b/,/(?:minimum|maximum)FractionDigits|\.toFixed\(/),
    'مسار الصفر قد يتجاوز التنسيق','Zero may bypass formatting',
    'قارن الصفر الموقّع بالقيم الصغيرة عند اشتراط منزلتين، وتحقق من ثبات الدقة واللغة.',
    'Compare signed zero with nearby values when two fraction digits are required. Verify precision and locale.')
  add('locale',jsRefs(/\b(?:locale|language)\b[^;{}\n]{0,60}\|\|[^;{}]{0,100}\{?[^;{}]{0,100}\.toLocaleString\(\s*undefined\s*,/i),
    'قد تتغيّر النتيجة بلغة النظام','Output may depend on the machine locale',
    'عطّل التوطين وحدّد المنازل العشرية. قارن الناتج على جهازين بلغتين مختلفتين ثم جرّب لغة صريحة.',
    'Disable localization, specify fraction digits and compare two system locales. Check explicit localization separately.')
  const days:string[]=[]
  for(const f of ordered){
    if(!f.path.endsWith('.dart'))continue
    for(const m of f.text.matchAll(/\b(\w+)\s*\.\s*difference\(\s*(?:\w+|DateTime\([^)]{1,160}\))\s*\)\s*\.\s*inDays\b/g)){
      const start=m.index??0
      const before=f.text.slice(Math.max(0,start-400),start)
      const after=f.text.slice(start,start+380)
      const local=Array.from(before.matchAll(/\b(\w+)\s*=\s*DateTime\(\s*\w+\.year\s*,\s*\w+\.month\s*,\s*\w+\.day\s*,?\s*\)/g))
      if(local.some(item=>item[1]===m[1]) && /أمس|yesterday/i.test(after)){
        days.push(f.path+':'+f.text.slice(0,start).split('\n').length)
        if(days.length===8)break
      }
    }
    if(days.length===8)break
  }
  add('calendar-days',days,'قد يظهر «أمس» على أنه «اليوم»','Yesterday may appear as today',
    'قارن منتصفَي ليل محليين عند تقديم الساعة. حوّل مكونات التاريخ المحلي إلى يومين بتوقيت UTC وقارن النتيجة. لا تغيّر حساب المدة الزمنية الفعلية.',
    'Compare local midnights across a spring clock change with UTC dates built from the same calendar fields. Keep elapsed time calculations separate.')
  const forward=/fromGregorian\([^;]{0,300}(?:dayOffset|adjustment)\s*:/
  const calendarFiles=/\.(dart|[cm]?[jt]sx?|kt|swift|java|cs|vue)$/i
  add('date',refs(/(?:gregorian|date|value)\s*:\s*[\w.]+\.toGregorian\(\)\s*[,;]/,forward,calendarFiles),
    'تحويل عكسي قد يتجاهل تصحيح اليوم','Reverse date conversion may omit day correction',
    'قارن المناسبة في الشبكة والقائمة عند صفر و±1 و±2. ابحث عن التاريخ يومًا بيوم ثم أعد الاختبار عند نهاية السنة.',
    'Compare the list with the grid at 0, ±1 and ±2. Search forward one day at a time and repeat across year end.')
  add('header',refs(/fromGregorian\(\s*DateTime\([^)]+\)\s*,?\s*\)/,forward,calendarFiles),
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
  add('errors',refs(/\bcatch\s*(?:\([^\n)]*\))?\s*\{\s*\}/,undefined,calendarFiles),
    'معالجة استثناء فارغة','Empty error handler','جرّب مدخلًا يسبّب الاستثناء. افحص التحقّق التالي والقيمة البديلة، وتأكد أن العملية لا تُعلن نجاحًا خاطئًا.','Trigger the exception. Check subsequent validation and fallback values, then verify the operation does not report a false success.')
  add('documented-catch',refs(/\bcatch\s*(?:\([^\n)]*\))?\s*\{\s*(?:\/\/[ \t]*\r?\n\s*)+\}/,undefined,calendarFiles),
    'معالجة فارغة مع تعليق','Commented catch without executable handling',
    'اقرأ التعليق وتحقق من مسار التعافي أو إبلاغ المستخدم قبل تصنيف الحالة عيبًا.',
    'Read the comment and verify recovery or reporting elsewhere before classifying a defect.')
  // Test doubles cannot establish runtime wiring. Exclude them before taking
  // the first few examples so they cannot crowd real application paths out.
  const testPath=/(?:^|\/)(?:__tests__|tests?|integration_test|androidTest)\/|[._](?:test|spec)\.[^/]+$/i
  const runtime=ordered.filter(f=>!testPath.test(f.path.replaceAll('\\','/')))
  const overrides=new Set(runtime.flatMap(f=>Array.from(f.text.matchAll(/\b(\w+)\.overrideWith(?:Value)?\(/g),m=>m[1])))
  const providers=runtime.filter(f=>f.text.includes('UnimplementedError(')).flatMap(f=>
    Array.from(f.text.matchAll(/\bfinal\s+(\w+)\s*=\s*Provider[^;]{0,250}UnimplementedError\(/g))
      .filter(m=>overrides.has(m[1])).map(m=>f.path+':'+f.text.slice(0,(m.index??0)+m[0].length).split('\n').length))
  add('binding',providers,'بديل مهيّأ عند التشغيل','Runtime override found',
    'وُجد تعريف بديل للمزوّد. اختبر بدء التطبيق قبل تصنيف الاستثناء عطلًا.','A provider override exists. Verify startup before classifying it as a failure.')
  const unfinished=[
    ...refs(/(?:\bthrow\s+(?:new\s+)?UnimplementedError\(|onPressed:\s*\(\)\s*\{\s*\}|onClick=\{\(\)\s*=>\s*\{\s*\}\})/,undefined,calendarFiles,runtime),
    ...refs(/(?:^|[;{=>])\s*todo!\(\)/m,undefined,/\.rs$/i,runtime),
  ]
  add('stub',unfinished.filter(ref=>!providers.includes(ref)),
    'مسار قد يكون غير مكتمل','Possibly incomplete path','تحقق من وصول المستخدم للمسار وأثر الضغط الفعلي.','Check reachability and the observable effect of the action.')
  return leads
}
