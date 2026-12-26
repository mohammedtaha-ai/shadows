import { useEffect, useRef, useState } from 'react'
import { inspectionFile, inspectionPage } from '@/api/code'
import { Button } from '@/components/ui/button'
import { useLocale } from '@/i18n'
import { inspectSources, type Source } from './inspection'
import { recommend, verifyReport } from './behavior'

const isReport=(path:string)=>path.endsWith('.elon-checks.json')

async function readProject(id: string, signal: AbortSignal, progress: (n:number,total:number)=>void) {
  let after: string | undefined
  let generation: number | undefined
  const files:string[]=[]
  for(let page=0;page<50;page++){
    const result = await inspectionPage(id, signal, after)
    if(result.state!=='ready' || (generation!==undefined && generation!==result.generation)) throw Error()
    generation=result.generation
    for(const entry of result.entries){
      if(entry.kind==='file' && (isReport(entry.path)||/\.(dart|rs|tsx?|jsx?|[cm]js|kt|swift|java|cs|py|go|vue)$/i.test(entry.path))
        && !/(^|\/)(test|tests|integration_test|generated|vendor|build|fixtures|node_modules|target)\/|[._](test|spec|g|min|generated)\.|frb_generated/i.test(entry.path))files.push(entry.path)
    }
    if(!result.next) break
    if(page===49) throw Error()
    after=result.next
  }
  files.sort((a,b)=>priority(a)-priority(b)||a.localeCompare(b))
  const sources:Source[]=[]
  let bytes=0
  let cursor=0
  let completed=0
  const limit=Math.min(files.length,1200)
  async function worker(){
    while(cursor<limit && bytes<16*1024*1024){
      const path=files[cursor++]
      const f=await inspectionFile(id, path, signal)
      if(f.state==='text' && f.size<=512*1024 && bytes+f.size<=16*1024*1024){
        bytes+=f.size
        sources.push({path,text:f.text})
      }
      progress(++completed,limit)
    }
  }
  await Promise.all(Array.from({length:4},worker))
  const end=await inspectionPage(id, signal, undefined, 1)
  if(end.generation!==generation || end.state!=='ready')throw Error()
  const code=sources.filter(f=>!isReport(f.path))
  const byName=new Map(code.map(f=>[f.path,f.text]))
  const records=sources.filter(f=>isReport(f.path)).sort((a,b)=>a.path.localeCompare(b.path)).slice(0,32)
  const reports=await Promise.all(records.map(f=>verifyReport(f.path,f.text,byName).catch(()=>null)))
  const total=files.filter(path=>!isReport(path)).length
  const suggestions=code.filter(f=>/\.[cm]?js$/i.test(f.path)).map(f=>({file:f.path,family:recommend(f.text)}))
    .filter(s=>s.family&&!reports.some(r=>r?.file===s.file&&r.family===s.family)).slice(0,5)
  return {count:code.length,total,leads:inspectSources(code),reports,suggestions,skipped:files.length-total-records.length}
}

function priority(path:string){
  if(isReport(path))return 2
  return /calendar|hijri|invoice|commercial|erp|costing|currency|money|ledger|prayer|notification/i.test(path)?0:1
}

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
      {result.leads.length===0 && <p>{ar?'لم تلتقط القواعد المحدودة إشارة. لا يُثبت ذلك سلامة المشروع.':'No matches under these limited rules. This does not establish correctness.'}</p>}
      {result.leads.map(item=><div key={item.kind} className="space-y-1 py-2">
        <strong>{ar?item.ar:item.en}</strong>
        {item.experiment && <p>{ar?'اختلافات في محاكاة الصيغة':'Formula simulation mismatches'} <bdi dir="ltr">{item.experiment}</bdi></p>}
        <p>{ar?item.testAr:item.testEn}</p>
        {item.refs.map(ref=><div dir="ltr" className="break-all font-mono text-xs" key={ref}>{ref}</div>)}
      </div>)}
    </div>}
  </div>
}
