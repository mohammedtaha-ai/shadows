import { useEffect, useRef, useState } from 'react'
import { Button } from '@/components/ui/button'
import { useLocale } from '@/i18n'
import { readProject } from './inspection-reader'

export function Inspection({projectId}:{projectId:string}){
  const ar=useLocale().locale==='ar'
  const [result,setResult]=useState<Awaited<ReturnType<typeof readProject>>>()
  const [progress,setProgress]=useState('')
  const [error,setError]=useState(false)
  const active=useRef<AbortController|null>(null)
  useEffect(()=>()=>{active.current?.abort();active.current=null},[])
  async function start(){
    if(active.current){active.current.abort();active.current=null;setProgress('');return}
    const controller=new AbortController()
    active.current=controller
    setResult(undefined);setError(false);setProgress('…')
    const timer=setTimeout(()=>controller.abort(),90000)
    try{
      const data=await readProject(projectId,controller.signal,(n,total)=>{
        if(active.current===controller)setProgress(n+' / '+total)
      })
      if(active.current===controller)setResult(data)
    }catch{
      if(active.current===controller)setError(true)
    }finally{
      clearTimeout(timer)
      controller.abort()
      if(active.current===controller){active.current=null;setProgress('')}
    }
  }
  return <div className="space-y-2 border-y py-3">
    <Button variant="outline" type="button" onClick={()=>void start()}>
      {progress?(ar?'إيقاف الفحص':'Stop inspection'):(ar?'افحص الكود محليًا':'Inspect code locally')}
    </Button>
    <p className="text-xs text-muted-foreground">{ar?'ملفات المشروع الحالي فقط. لا يغيّر الملفات ولا يرسلها لنموذج. النتائج مؤشرات تحتاج تجربة.':'Current project files only. No edits or model calls. Verify each lead by running the scenario.'}</p>
    <p role="status">{progress || (result && (ar?'ملفات المصدر المقروءة':'Source files read')+' '+result.count+' / '+result.total)}</p>
    {error && <p role="alert">{ar?'تعذّر إكمال القراءة. تحقّق من اتصال المشروع واكتمال الفهرسة ثم أعد المحاولة.':'Read incomplete. Check the connection and project index, then retry.'}</p>}
    {result && <div>
      <p className="text-xs text-muted-foreground" data-support={result.supportCount}>
        {ar?'من المقروء، ملفات اختبار وقياس وأمثلة':'Tests, benchmarks and fixtures read'} {result.supportCount}
        {' · '}{ar?'مصادر مستبعدة بقواعد المسار':'Excluded by path'} {result.excluded}
        {' · '}{ar?'أنواع أخرى في الفهرس':'Other indexed files'} {result.other}
      </p>
      {result.total!==result.count && <p role="alert">
        {ar?'تغطية جزئية. خارج حد الملفات أو الحجم':'Partial coverage. File or byte limit'} {result.outside}
        {' · '}{ar?'غير مقروءة أو أكبر من 512 كيلوبايت':'Unreadable or over 512 KiB'} {result.unreadable}
      </p>}
      {(result.reports.length>0 || result.skipped>0) && <section className="space-y-2 py-2">
        <strong>{ar?'فحوص السلوك':'Behavior checks'}</strong>
        <p>{ar?'قراءة سجلات محلية فقط. تطابق بصمة المصدر لا يثبت صحة التنفيذ أو هوية المنفّذ.':'Local records only. Matching source does not prove execution or authorship.'}</p>
        {result.skipped>0 && <p role="alert">{ar?'سجلات خارج حدود العينة':'Records outside sample limits'} {result.skipped}</p>}
        {result.reports.map((r,i)=>r?<div key={i} data-probe={r.family} data-mismatches={r.mismatches} data-errors={r.errors} data-total={r.total}>
          <div className="break-all font-mono text-xs" dir="ltr">{r.file} · {r.family}</div>
          <p>{ar?'الحالات':'Cases'} {r.total} · {ar?'الاختلافات':'Mismatches'} {r.mismatches} · {ar?'تعذّر القياس':'Errors'} {r.errors}</p>
          {r.examples.length>0 && <details>
            <summary>{ar?'مدخلات لإعادة التجربة':'Reproduce with these inputs'}</summary>
            {r.inputs.map((input,j)=><div className="break-all font-mono" dir="ltr" key={r.examples[j]}>#{r.examples[j]} · {input}</div>)}
          </details>}
        </div>:<p key={i} role="alert" data-probe="invalid">{ar?'تجاهلنا سجلًا غير مطابق. راجع المصدر والبصمة والحالات.':'Record rejected. Check source, digest and cases.'}</p>)}
      </section>}
      {result.suggestions.length>0 && <details>
        <summary>{ar?'تجارب سلوك مقترحة':'Suggested behavior checks'}</summary>
        <p>{ar?'راجع العقد قبل تشغيل أداة elon-probe على نسخة عامة منفصلة. لا تنفّذ هذه الشاشة أي ملف.':'Check the contract before running elon-probe on a separate reviewed public copy. This screen executes no files.'}</p>
        {result.suggestions.map(s=><p className="break-all" dir="ltr" key={s.file}>{s.file} · {s.family}</p>)}
      </details>}
      {result.leads.length===0 && <p>{ar?'لم تلتقط القواعد إشارة في ملفات المنتج المقروءة. لا يُثبت ذلك سلامة المشروع.':'No matches in the product sources read. This does not establish correctness.'}</p>}
      {result.leads.map(item=><div key={item.kind} className="space-y-1 py-2">
        <strong>{ar?item.ar:item.en}</strong>
        {item.experiment && <p>{ar?'اختلافات في محاكاة الصيغة':'Formula simulation mismatches'} <bdi dir="ltr">{item.experiment}</bdi></p>}
        <p>{ar?item.testAr:item.testEn}</p>
        {item.refs.map(ref=><div dir="ltr" className="break-all font-mono text-xs" key={ref}>{ref}</div>)}
      </div>)}
      {result.supportLeads.length>0 && <details>
        <summary>{ar?'ملاحظات على الاختبارات والقياسات والأمثلة':'Test, benchmark and fixture observations'}</summary>
        <p>{ar?'قد تتعمّد هذه الملفات إثارة الأخطاء. تحقّق من غرض الاختبار.':'Errors can be intentional here. Check the purpose of the test.'}</p>
        {result.supportLeads.map(item=><div key={item.kind} className="py-2">
          <strong>{ar?item.ar:item.en}</strong>
          {item.refs.map(ref=><div dir="ltr" className="break-all font-mono text-xs" key={ref}>{ref}</div>)}
        </div>)}
      </details>}
    </div>}
  </div>
}
