import { useState } from 'react'
import { Button } from '@/components/ui/button'
import { Input } from '@/components/ui/input'
import { comparable } from './elon-trial'

type Props = { ar: boolean; projectId: string; revision: string; issue: string; plan: string; blocked: boolean }

function download(name: string, value: unknown) {
  const link = document.createElement('a')
  link.href = URL.createObjectURL(new Blob([JSON.stringify(value,null,2)],{type:'application/json'}))
  link.download = name
  link.click()
  setTimeout(()=>URL.revokeObjectURL(link.href),30000)
}

export function Evidence({ar,projectId,revision,issue,plan,blocked}: Props) {
  const [values,set] = useState<Record<string,string>>({})
  const labels = ar ? ['اسم المنفذ','اسم المراجع','دليل الفشل قبل الإصلاح','دليل النجاح بعد الإصلاح','دليل الفحوص الإضافية'] :
    ['Implementer name','Reviewer name','Failure evidence before repair','Passing evidence after repair','Additional control evidence']
  const fields = ['implementer','reviewer','before','after','controls']
  const populated = fields.every(k=>comparable(values[k]??''))
  const same = populated && comparable(values.implementer).toLowerCase() === comparable(values.reviewer).toLowerCase()
  const repeated = populated && new Set(fields.slice(2).map(k=>comparable(values[k]))).size!==3
  const [confirmed,confirm] = useState(false)
  const ready = !blocked && populated && !same && !repeated && confirmed
  return <details className="space-y-2 border-t pt-2">
    <summary className="cursor-pointer">{ar?'توثيق التحقق المستقل':'Record independent review'}</summary>
    {fields.map((k,i)=><label className="block" key={k}>{labels[i]}
      <Input dir="auto" maxLength={400} value={values[k]??''} onChange={e=>{confirm(false);set({...values,[k]:e.target.value})}} />
    </label>)}
    {same && <p role="alert">{ar?'يلزم مراجع آخر.':'A different reviewer is required.'}</p>}
    {repeated && <p role="alert">{ar?'أدخل مراجع أدلة منفصلة.':'Use distinct evidence references.'}</p>}
    <label className="block"><input type="checkbox" disabled={blocked||!populated||same||repeated} checked={confirmed} onChange={e=>confirm(e.target.checked)} /> {ar?'تحققت من الفشل ثم النجاح ونجاح الضوابط.':'I checked the failure, subsequent pass and passing controls.'}</label>
    <p>{ar?'إقرار يدوي للمراجعة فقط. لا يتحقق من الهوية أو محتوى الأدلة ولا يجيز النشر.':'Self-reported. Identity and evidence are unverified. No release authorization.'}</p>
    <Button type="button" disabled={!ready} onClick={()=>download('elon-evidence.json',{format:'elon-evidence/v1',project:projectId,revision,issue,planRef:plan,...values,red:true,green:true,controlsPassed:true,authority:'personal',releaseAuthorized:false})}>{ar?'تصدير الأدلة':'Export evidence'}</Button>
  </details>
}

type LessonRecord={author:string;text:string;revision:string}

function Approval({ar,lesson,project,source}:{ar:boolean;lesson:LessonRecord;project:string;source:{name:string;digest:string}}){
  const [reviewer,setReviewer]=useState('')
  const [reference,setReference]=useState('')
  const [confirmed,confirm]=useState(false)
  const valid=comparable(reviewer) && comparable(reference) &&
    comparable(reviewer).toLowerCase()!==comparable(lesson.author).toLowerCase()
  return <fieldset className="space-y-2">
    <legend>{ar?'اعتماد محلي لهذه النسخة فقط':'Local approval for this revision only'}</legend>
    <p>{ar?'اكتب اسمًا مختلفًا عن الكاتب. هذا إقرار شخصي دون تحقق من الهوية أو تطبيق تلقائي.':'Enter a different name from the author. Personal declaration only. Identity is unverified and nothing is applied automatically.'}</p>
    <label className="block">{ar?'صاحب الاعتماد':'Approver'}<Input value={reviewer} maxLength={100} onChange={e=>{setReviewer(e.target.value);confirm(false)}}/></label>
    <label className="block">{ar?'مرجع الاعتماد':'Decision reference'}<Input value={reference} maxLength={200} onChange={e=>{setReference(e.target.value);confirm(false)}}/></label>
    <label className="block"><input type="checkbox" checked={confirmed} onChange={e=>confirm(e.target.checked)}/> {ar?'راجعت المصدر والدرس وأوافق على اقتراحه كقاعدة':'I reviewed the source and approve proposing this lesson as a rule'}</label>
    <Button type="button" disabled={!valid||!confirmed} onClick={()=>download('elon-lesson-approval.json',{
      format:'elon-lesson-approval/v1',project,revision:lesson.revision,author:lesson.author,lesson:lesson.text,
      source:source.name,digest:source.digest,reviewer,reference,autoPromote:false
    })}>{ar?'تصدير الاعتماد':'Export approval'}</Button>
  </fieldset>
}

export function Lesson({ar,projectId,revision}:{ar:boolean;projectId:string;revision:string}) {
  const [raw,setRaw]=useState('')
  const [author,setAuthor]=useState('')
  const [text,setText]=useState('')
  const [source,setSource]=useState<{name:string;digest:string}|null>(null)
  const [error,setError]=useState(false)
  const [loading,setLoading]=useState(false)
  let lesson: LessonRecord|undefined
  if (source && raw.trim()) {
    try {
      const row = JSON.parse(raw)
      if (row?.format==='elon-lesson/v1' && row.project===projectId && row.source===source.name && row.digest===source.digest &&
          row.revision===revision && row.autoPromote===false &&
          [row.author,row.text,row.revision].every(x=>typeof x==='string' && comparable(x))) lesson=row
    } catch { /* A partial paste is invalid until complete. */ }
  }
  return <details className="space-y-2 border-t pt-2">
    <summary className="cursor-pointer">{ar?'درس مرتبط بملف':'File-based lesson'}</summary>
    <p>{ar?'اختر ملف المصدر من مشروعك حتى ٢ ميغابايت. نحسب بصمته محليًا. لا تُرسل محتوياته. يتحقق الفحص من الاسم والمحتوى فقط داخل المشروع المختار.':'Select a project file up to 2 MiB. Its digest is computed locally. Only name and content are checked within the selected project.'}</p>
    <label className="block">{ar?'ملف المصدر':'Source file'}
      <Input type="file" disabled={loading} onChange={async e=>{
        const file=e.target.files?.[0]
        setSource(null);setError(false);setText('');setAuthor('')
        if(!file) return
        if(!file.size||file.size>2097152){setError(true);return}
        setLoading(true)
        try{
          const bytes=await crypto.subtle.digest('SHA-256',await file.arrayBuffer())
          setSource({name:file.name,digest:Array.from(new Uint8Array(bytes),v=>v.toString(16).padStart(2,'0')).join('')})
        } catch {setError(true)} finally {setLoading(false)}
      }}/>
    </label>
    {error && <p role="alert">{ar?'تعذّر فحص الملف. راجع الحجم والصلاحيات.':'Cannot read file. Check size and permissions.'}</p>}
    {source && <>
      <label className="block">{ar?'كاتب الدرس':'Lesson author'}<Input value={author} maxLength={100} onChange={e=>setAuthor(e.target.value)}/></label>
      <label className="block">{ar?'نص الدرس':'Lesson text'}<Input value={text} maxLength={900} onChange={e=>setText(e.target.value)}/></label>
      <Button type="button" disabled={!comparable(revision)||!comparable(author)||!comparable(text)} onClick={()=>download('elon-lesson.json',{format:'elon-lesson/v1',project:projectId,revision,author,text,source:source.name,digest:source.digest,autoPromote:false})}>{ar?'حفظ الدرس كملف':'Save lesson as file'}</Button>
      <label className="block">{ar?'الصق سجل الدرس السابق':'Paste saved lesson'}<textarea dir="ltr" className="w-full rounded-md border p-2" value={raw} maxLength={16000} onChange={e=>setRaw(e.target.value)}/></label>
      {raw.trim() && (lesson ? <p role="status" className="break-all">{ar?'تطابق المصدر. الدرس للمراجعة فقط':'Matching source. Review only'} · {lesson.revision} · {lesson.author} · {lesson.text}</p> :
        <p role="alert">{ar?'السجل غير صالح أو تغيّر المصدر أو المشروع أو الإصدار.':'Invalid record, changed source, project or revision.'}</p>)}
      {lesson && <Approval key={raw} ar={ar} lesson={lesson} project={projectId} source={source}/>}
    </>}
  </details>
}
