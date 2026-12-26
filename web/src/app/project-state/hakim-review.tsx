// A person's local review. Nothing here changes the machine verdict or approves work.
import { useEffect, useState } from 'react'
import { Button } from '@/components/ui/button'
import { Input } from '@/components/ui/input'
import { useLocale } from '@/i18n'
import { criteria } from './hakim-catalog'
import { ElonWorkflow } from './elon-workflow'
import { Inspection } from './inspection-panel'

const words = {
  ar: {
    blockers: 'عرض الإخفاقات', receipt: 'إيصال المراجعة المحلية', source: 'مصدر الدليل بحسب إفادتك',
    authors: ['غير محدد', 'المنفّذ', 'مراجع مستقل', 'مستخدم فعلي', 'فحص آلي'],
    caution: 'الإيصال يضم المراجع المحفوظة للنسخة الحالية فقط. راجعه قبل مشاركته. لا يُعدّ إذن نشر.',
    title: 'مراجعة إيلون', search: 'ابحث بالرقم أو الموضوع', result: 'البند', revision: 'معرّف النسخة التي تفحصها',
    intro: 'تقييمك الشخصي محفوظ في هذا المتصفح لهذا المشروع. أدخل معرّف النسخة يدويًا. لا تُدخل أسرارًا. لا يعتمد التقييم عمل الوكيل.',
    states: ['لم يُفحص', 'مثبت', 'جزئي', 'فشل', 'متقادم', 'لا ينطبق'],
    level: 'تقديرك لنضج النتيجة', outcome: 'نطاق المراجعة', project: 'المشروع', all: 'كل الحالات',
    levels: ['مفقودة', 'جزئية', 'تعمل', 'صحيحة', 'مكتملة', 'سهلة الاستخدام', 'ناضجة', 'متقنة', 'متميزة'],
    previous: 'السابق', next: 'التالي', evidence: 'مرجع الدليل أو سبب الاستثناء', state: 'حكمك', save: 'حفظ المراجعة',
    saved: 'حُفظت المراجعة', failed: 'تعذّر الوصول للتخزين المحلي. لم تُحفظ التغييرات.', filter: 'تصفية الأحكام',
    empty: 'لا توجد بنود مطابقة', reviewed: 'بنود مسجلة', old: 'لم تُراجع هذه النسخة. توجد مراجعة سابقة على نسخة أخرى.',
    delete: 'مسح الحكم', clear: 'تأكيد المسح', cancel: 'إلغاء', optional: 'اختر المستوى',
    conflict: 'تغيّر الحكم في نافذة أخرى. انسخ مرجعك وأعد فتح المراجعة.',
    maturity: 'لتقييم مستوى النضج افتح البند X010 لنتيجة مرتبطة بأدلة سارية.',
    same: 'تغيير النسخة ينقل أحكام النسخة السابقة إلى حالة متقادمة عند العرض. احفظ المراجع خارج المتصفح قبل مسح بياناته.',
  },
  en: {
    blockers: 'Show blockers', receipt: 'Local review receipt', source: 'Reported evidence source',
    authors: ['Unspecified', 'Implementer', 'Independent reviewer', 'Actual user', 'Automated check'],
    caution: 'Includes saved references for this revision only. Review before sharing. This does not authorize release.',
    title: 'Elon review', search: 'Search by ID or topic', result: 'Criterion', revision: 'Revision under review',
    intro: 'Your personal review stays in this browser for this project. Enter the revision manually. Keep secrets out. Saving does not approve any agent work.',
    states: ['Unchecked', 'Verified', 'Partial', 'Failed', 'Stale', 'Not applicable'],
    level: 'Your outcome maturity assessment', outcome: 'Review scope', project: 'Project', all: 'All states',
    levels: ['Missing', 'Partial', 'Working', 'Correct', 'Complete', 'Usable', 'Mature', 'Well-crafted', 'Excellent'],
    previous: 'Previous', next: 'Next', evidence: 'Evidence reference or exception reason', state: 'Your verdict', save: 'Save review',
    saved: 'Review saved', failed: 'Local storage unavailable. Changes were not saved.', filter: 'Filter verdicts',
    empty: 'No matching criteria', reviewed: 'Recorded criteria', old: 'Not reviewed on this revision. A different revision has a review.',
    delete: 'Clear verdict', clear: 'Confirm removal', cancel: 'Cancel', optional: 'Choose a level',
    conflict: 'Another window changed this verdict. Copy your reference and reopen the review.',
    maturity: 'To assess maturity, open X010 for an outcome with current linked evidence.',
    same: 'Other revisions appear as stale. Keep evidence references elsewhere before clearing browser data.',
  },
}
type Entry = { state: number; ref: string; revision: string; time: string; level: number | null; source?: number }
type Ledger = Record<string, Entry>
const select = 'block w-full min-w-0 max-w-full rounded-md border bg-background p-2 text-sm'
function read(key: string): Ledger | null {
  try {
    const data: Ledger = JSON.parse(localStorage.getItem(key) ?? '{}')
    if (!data || Array.isArray(data) || typeof data !== 'object') return null
    for (const [id, e] of Object.entries(data)) {
      if (!e || !criteria.some(c => id === recordKey(c.id, e.revision)) || !Number.isInteger(e.state) || e.state < 1 || e.state > 5 ||
        typeof e.ref !== 'string' || !e.ref.trim() || typeof e.revision !== 'string' || !e.revision.trim() ||
        typeof e.time !== 'string' || !Number.isFinite(Date.parse(e.time)) ||
        (e.source !== undefined && (!Number.isInteger(e.source) || e.source < 0 || e.source >= words.en.authors.length)) ||
        (e.level !== null && (!Number.isInteger(e.level) || e.level < 0 || e.level > 8))) return null
    }
    return data
  } catch { return null }
}
const recordKey = (id: string, revision: string) => id + '/' + revision

export function ElonReview({ projectId, outcomes }: { projectId: string; outcomes: {outcome_id: string; title: string}[] }) {
  const { locale } = useLocale()
  const t = words[locale]
  const [scope, setScope] = useState('')
  const [revision, setRevision] = useState('')
  const [dirty, setDirty] = useState(false)
  const [open, setOpen] = useState(false)
  const target = scope
  const missing = scope !== '' && !outcomes.some(o => o.outcome_id === scope)
  const key = 'shadows.hakim.v1.' + JSON.stringify([projectId, target])
  return <div className="min-w-0 space-y-3">
    <Button variant="outline" aria-expanded={open} disabled={dirty} onClick={() => setOpen(!open)}>{t.title} · {criteria.length}</Button>
    {open && <section aria-label={t.title} className="min-w-0 space-y-3 rounded-xl border p-3 text-sm">
      <p>{t.intro}</p>
      <Inspection key={projectId} projectId={projectId} />
      <p>{t.maturity}</p>
      <label className="block">{t.outcome}
        <select className={select} disabled={dirty} value={target} onChange={e => setScope(e.target.value)}>
          <option value="">{t.project}</option>
          {missing && <option value={scope} disabled>{t.states[4]}</option>}
          {outcomes.map(o => <option key={o.outcome_id} value={o.outcome_id}>{o.title}</option>)}
        </select>
      </label>
      <label className="block">{t.revision}
        <Input dir="ltr" disabled={dirty} value={revision} maxLength={96} onChange={e => setRevision(e.target.value)} />
      </label>
      <p className="text-xs text-muted-foreground">{t.same}</p>
      {missing && <p role="alert">{t.states[4]}</p>}
      {missing && dirty && <Button variant="outline" onClick={() => { setDirty(false); setScope('') }}>
        {locale === 'ar' ? 'تجاهل المسودة' : 'Discard draft'}
      </Button>}
      <fieldset className="min-w-0 space-y-3" disabled={missing}>
        <ReviewRows projectId={projectId} key={key} storageKey={key} revision={revision.trim()} linked={target !== ''} dirty={dirty} setDirty={setDirty} />
      </fieldset>
      {missing && <Button variant="outline" onClick={() => { setDirty(false); setScope('') }}>{t.cancel}</Button>}
    </section>}
  </div>
}

function ReviewRows({ projectId, storageKey, revision, linked, dirty, setDirty }: {
  projectId: string; storageKey: string; revision: string; linked: boolean; dirty: boolean; setDirty: (v: boolean) => void
}) {
  const { locale } = useLocale()
  const t = words[locale]
  const [ledger, setRows] = useState(() => read(storageKey))
  const [query, setQuery] = useState('')
  const [filter, setFilter] = useState(-1)
  const [at, setAt] = useState(0)
  const [message, setMessage] = useState('')
  useEffect(() => {
    function sync(event: StorageEvent) {
      if (event.key !== storageKey && event.key !== null) return
      if (dirty) { setMessage(t.conflict); return }
      setRows(read(storageKey))
      setMessage('')
    }
    window.addEventListener('storage', sync)
    return () => window.removeEventListener('storage', sync)
  }, [storageKey, dirty, t.conflict])
  if (ledger === null) return <p role="alert">{t.failed}</p>
  const rows: Ledger = {}
  for (const [k, value] of Object.entries(ledger)) {
    const id = k.slice(0, 4)
    if (!rows[id] || rows[id].time < value.time) rows[id] = value
  }
  for (const id of Object.keys(rows)) rows[id] = ledger[recordKey(id, revision)] ?? rows[id]
  const stateOf = (e?: Entry) => !e ? 0 : revision && e.revision !== revision ? 4 : e.state
  const ids = (state: number) => criteria.filter(c => stateOf(rows[c.id]) === state).map(c => c.id)
  const blockers = ids(3)
  const entries = Object.entries(rows).filter(([,e]) => e.revision === revision).map(([id,e]) => ({
    id, ...e, state: words.en.states[e.state], source: words.en.authors[e.source ?? 0],
  }))
  const hits = criteria.filter(c => (filter === -1 || stateOf(rows[c.id]) === filter) &&
    [c.id, c.ar, c.check, c.en].join(' ').toLowerCase().includes(query.trim().toLowerCase()))
  const index = Math.min(at, hits.length - 1)
  const item = hits[index]
  const saved = item && rows[item.id]
  function save(id: string, value: Entry | null) {
    const latest = read(storageKey)
    const k = recordKey(id, revision)
    if (!latest) { setMessage(t.failed); return }
    if (JSON.stringify(latest[k]) !== JSON.stringify(ledger?.[k])) { setMessage(t.conflict); return }
    if (value) latest[k] = value
    else delete latest[k]
    try {
      localStorage.setItem(storageKey, JSON.stringify(latest))
      setRows(latest)
      setDirty(false)
      setMessage(t.saved)
    } catch { setMessage(t.failed) }
  }
  return <>
    {revision && <>
      {blockers.length > 0 && <Button variant="outline" disabled={dirty}
        onClick={() => { setQuery(''); setAt(0); setFilter(3); setMessage('') }}>{t.blockers} · {blockers.length}</Button>}
      <p>{t.reviewed} · <bdi>{entries.length} / {criteria.length}</bdi></p>
      <details>
        <summary className="cursor-pointer">{t.receipt}</summary>
        <p>{t.caution}</p>
        <textarea readOnly dir="ltr" className="w-full font-mono text-xs" rows={8} aria-label={t.receipt}
          value={JSON.stringify({
            format: 'elon-review/v1', authority: 'personal', scope: JSON.parse(storageKey.slice('shadows.hakim.v1.'.length)),
            revision, blockers, partial: ids(2), stale: ids(4), unchecked: ids(0), exceptions: ids(5), entries,
          }, null, 2)} />
      </details>
    </>}
    <Input type="search" aria-label={t.search} placeholder={t.search} value={query} disabled={dirty}
      onChange={e => { setQuery(e.target.value); setAt(0); setMessage('') }} />
    <select aria-label={t.filter} className={select} disabled={dirty} value={filter}
      onChange={e => { setFilter(Number(e.target.value)); setAt(0); setMessage('') }}>
      <option value={-1}>{t.all}</option>
      {t.states.map((label, i) => <option key={i} value={i}>{label} ({criteria.filter(c => stateOf(rows[c.id]) === i).length})</option>)}
    </select>
    {item ? <>
      <div className="flex flex-wrap items-center justify-between gap-2">
        <Button variant="outline" disabled={dirty || index <= 0} onClick={() => { setAt(index - 1); setMessage('') }}>{t.previous}</Button>
        <bdi>{index + 1} / {hits.length}</bdi>
        <Button variant="outline" disabled={dirty || index + 1 >= hits.length} onClick={() => { setAt(index + 1); setMessage('') }}>{t.next}</Button>
      </div>
      <h3 aria-live="polite" className="font-medium">{t.result} <bdi>{item.id}</bdi> · {locale === 'ar' ? item.ar : item.en}</h3>
      {locale === 'ar' && <p>{item.check}</p>}
      {saved && <p className="text-xs wrap-anywhere"><bdi>{saved.revision}</bdi> · <bdi>{saved.time}</bdi></p>}
      {saved && revision && saved.revision !== revision && <p>{t.old}</p>}
      <Verdict key={JSON.stringify([item.id, saved?.time, revision])} saved={saved} linked={linked && item.id === 'X010'}
        revision={revision} dirty={dirty} edit={v => {
          setMessage('')
          if (!v) setRows(read(storageKey))
          setDirty(v)
        }} save={value => save(item.id, value)} />
    </> : <p>{t.empty}</p>}
    <p role="status">{message}</p>
    <ElonWorkflow key={revision} projectId={projectId} revision={revision} blockers={blockers} dirty={dirty} />
  </>
}

function Verdict({ saved, revision, linked, dirty, edit, save }: {
  saved?: Entry; revision: string; linked: boolean; dirty: boolean; edit: (v: boolean) => void; save: (v: Entry | null) => void
}) {
  const { locale } = useLocale()
  const t = words[locale]
  const [state, setState] = useState(saved?.revision === revision ? saved.state : 0)
  const [ref, setRef] = useState(saved?.revision === revision ? saved.ref : '')
  const [level, setLevel] = useState(saved?.revision === revision ? saved.level : null)
  const [remove, setRemove] = useState(false)
  const [source, setSource] = useState(saved?.revision === revision ? saved.source ?? 0 : 0)
  return <div className="space-y-2">
    <label className="block">{t.state}
      <select className={select} disabled={!revision} value={state} onChange={e => { setState(Number(e.target.value)); edit(true) }}>
        {t.states.map((label,i) => <option key={i} value={i}>{label}</option>)}
      </select>
    </label>
    {linked && <label className="block">{t.level}
      <select className={select} disabled={!revision || state !== 1} value={level ?? -1}
        onChange={e => { const n = Number(e.target.value); setLevel(n < 0 ? null : n); edit(true) }}>
        <option value={-1}>{t.optional}</option>
        {t.levels.map((label,i) => <option key={i} value={i}>{i} · {label}</option>)}
      </select>
    </label>}
    <label className="block">{t.evidence}
      <Input value={ref} dir="auto" disabled={!revision} maxLength={250} onChange={e => { setRef(e.target.value); edit(true) }} />
    </label>
    <label className="block">{t.source}
      <select className={select} disabled={!revision} value={source}
        onChange={e => { setSource(Number(e.target.value)); edit(true) }}>
        {t.authors.map((name,i) => <option key={i} value={i}>{name}</option>)}
      </select>
    </label>
    <div className="flex flex-wrap gap-2">
      <Button disabled={!dirty || !revision || !ref.trim() || !state || (linked && state === 1 && level === null)}
        onClick={() => save({state, source, ref: ref.trim(), revision, time: new Date().toISOString(), level: linked && state === 1 ? level : null})}>{t.save}</Button>
      {dirty && <Button variant="outline" onClick={() => {
        setState(saved?.revision === revision ? saved.state : 0)
        setRef(saved?.revision === revision ? saved.ref : '')
        setLevel(saved?.revision === revision ? saved.level : null)
        setSource(saved?.revision === revision ? saved.source ?? 0 : 0)
        setRemove(false)
        edit(false)
      }}>{t.cancel}</Button>}
      {saved?.revision === revision && !dirty && <Button variant="outline" onClick={() => { if (remove) save(null); else setRemove(true) }}>{remove ? t.clear : t.delete}</Button>}
      {remove && !dirty && <Button variant="outline" onClick={() => setRemove(false)}>{t.cancel}</Button>}
    </div>
  </div>
}
