import { useState } from 'react'
import { useNavigate } from '@tanstack/react-router'
import { offerDraft } from '@/app/conversation'
import { Button } from '@/components/ui/button'
import { Input } from '@/components/ui/input'
import { useLocale } from '@/i18n'
import { Evidence, Lesson } from './elon-evidence'
import { comparable, draftFor, readTrial, stages, tasks, type Stage, type Task } from './elon-trial'

type Props = { projectId: string; revision: string; blockers: string[]; dirty: boolean }

export function ElonWorkflow(props: Props) {
  const ar = useLocale().locale === 'ar'
  const [open, setOpen] = useState(false)
  return <div className="space-y-3 rounded-lg border bg-muted/20 p-3">
    <Button type="button" variant="outline" aria-expanded={open} onClick={() => setOpen(!open)}>
      {ar ? 'مختبر إيلون' : 'Elon lab'}
    </Button>
    <p className="text-xs text-muted-foreground">{ar ? 'جهّز مهمة للمخطّط أو تحقّق من سجل التجربة على جهازك.' : 'Prepare a Planner task or check a trial report locally.'}</p>
    {open && <Lab {...props} />}
  </div>
}

function Lab({ projectId, revision, blockers, dirty }: Props) {
  const ar = useLocale().locale === 'ar'
  const navigate = useNavigate()
  const [task,setTask] = useState<Task>('logic')
  const [stage,setStage] = useState<Stage>('plan')
  const [issue,setIssue] = useState('')
  const [plan,setPlan] = useState('')
  const [questions,setQuestions] = useState('')
  const [held,setHeld] = useState(false)
  const [raw,setRaw] = useState('')
  const canOffer = !dirty && comparable(revision) && comparable(issue) &&
    (stage === 'plan' || (comparable(plan) && !questions.trim()))
  const message = draftFor(stage,task,ar,revision,issue,plan,blockers) +
    (stage === 'plan' && questions.trim() ? '\n' + JSON.stringify({ questions: questions.trim() }) : '')
  const titles = ar ? ['التخطيط','الإصلاح','التحقق المستقل'] : ['Plan','Repair','Independent review']
  const domains = ar ? ['منطق التطبيق','الواجهة','البيانات'] : ['Logic','Interface','Data']
  const style = 'block w-full min-w-0 rounded-md border bg-background p-2 text-sm'
  let report
  if (raw.trim()) {
    try { report = readTrial(raw) } catch { report = null }
  }
  return <div className="space-y-3">
    <div className="grid gap-3 sm:grid-cols-2">
      <label>{ar ? 'نوع المهمة' : 'Task type'}
        <select className={style} value={task} onChange={e=>setTask(e.target.value as Task)}>
          {tasks.map((v,i)=><option key={v} value={v}>{domains[i]}</option>)}
        </select>
      </label>
      <label>{ar ? 'المرحلة' : 'Stage'}
        <select className={style} value={stage} onChange={e=>setStage(e.target.value as Stage)}>
          {stages.map((v,i)=><option key={v} value={v}>{titles[i]}</option>)}
        </select>
      </label>
    </div>
    <label className="block">{ar ? 'السلوك المطلوب اختباره' : 'Behavior to test'}
      <Input dir="auto" maxLength={700} value={issue} onChange={e=>setIssue(e.target.value)} />
    </label>
    <label className="block">{ar ? 'أسئلة مفتوحة' : 'Open questions'}
      <Input dir="auto" maxLength={500} value={questions} onChange={e=>setQuestions(e.target.value)} />
    </label>
    {stage !== 'plan' && <label className="block">{ar ? 'مرجع الخطة لهذه النسخة' : 'Plan reference for this revision'}
      <Input dir="auto" maxLength={240} value={plan} onChange={e=>setPlan(e.target.value)} />
    </label>}
    {!revision && <p>{ar ? 'أدخل معرّف النسخة أعلى المراجعة.' : 'Enter a revision above.'}</p>}
    {dirty && <p>{ar ? 'احفظ حكمك أو ألغِ تعديله أولًا.' : 'Save or discard your pending verdict first.'}</p>}
    {stage !== 'plan' && questions.trim() && <p role="alert">{ar ? 'احسم الأسئلة قبل المتابعة.' : 'Resolve open questions before continuing.'}</p>}
    {canOffer && <details>
      <summary className="cursor-pointer">{ar ? 'معاينة المسودة' : 'Preview draft'}</summary>
      {message.split('\n').map((line,i)=>line.startsWith('{')
        ? <pre key={i} className="whitespace-pre-wrap [overflow-wrap:anywhere] p-2 text-start text-xs" dir="ltr">{JSON.stringify(JSON.parse(line),null,2)}</pre>
        : <p key={i} dir="auto" className="py-1 text-start">{line}</p>)}
    </details>}
    <Button type="button" disabled={!canOffer} onClick={()=>{
      if (!offerDraft(projectId,message)) { setHeld(true); return }
      setHeld(false)
      void navigate({to:'/projects/$projectId/new',params:{projectId}})
    }}>{ar ? 'فتح مسودة المخطّط' : 'Open Planner draft'}</Button>
    {held && <p role="alert">{ar ? 'لديك مسودة سابقة. لم نستبدلها.' : 'Your existing draft was kept.'}</p>}
    <p className="text-xs text-muted-foreground">{ar ? 'ستراجع النص قبل الإرسال. الحقول مؤقتة وتُمسح عند إغلاق المختبر أو تغيير النسخة.' : 'Review before sending. Closing the lab or changing revision clears its fields.'}</p>
    {stage === 'verify' && <Evidence key={JSON.stringify([task,issue,plan,questions,dirty,blockers])} ar={ar} projectId={projectId} revision={revision} issue={issue} plan={plan} blocked={!canOffer || blockers.length>0} />}
    <Lesson ar={ar} projectId={projectId} revision={revision} />
    <label className="block border-t pt-3">{ar ? 'الصق محتوى run.json للتحقق محليًا' : 'Paste run.json to validate locally'}
      <textarea className={style+' font-mono'} dir="ltr" rows={3} value={raw} maxLength={524289} onChange={e=>setRaw(e.target.value)} />
    </label>
    {report === null && <p role="alert">{ar ? 'سجل غير مكتمل أو فشل التنفيذ أو تغيّرت الخطة.' : 'Incomplete report, failed stage or changed plan.'}</p>}
    {report && <div role="status" className="rounded-md border p-3">
      <strong>{ar ? 'تطابقت بصمات الخطط بين المرحلتين' : 'Plan digests match across stages'}</strong>
      <p>{ar ? 'الحزم' : 'Packages'} {report.packages} · {ar ? 'ملفات المصدر' : 'Source files'} {report.files}
        {report.changed !== null && <> · {ar ? 'تغيّرت' : 'Changed'} {report.changed}</>}</p>
      <p>{ar ? 'هذا فحص اتساق للسجل الملصق فقط. لا يثبت هوية المنفّذ أو نجاح الاختبارات أو صلة السجل بهذا المشروع. يلزم تحقق مستقل.' : 'Only the pasted record was checked. Identity, tests and association with this project still need independent verification.'}</p>
    </div>}
  </div>
}
