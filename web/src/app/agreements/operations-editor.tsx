// Structured fields edit the same OpenAPI document as the JSON view.
import { useState } from 'react'
import { cn } from 'cn'
import { Button } from '@/components/ui/button'
import { fieldClass } from '@/components/ui/input'
import { Ltr, useMessages } from '@/i18n'
import { object } from './agreement-document'
import { agreementsMessages } from './messages'
const methods = ['get', 'post', 'put', 'patch', 'delete', 'head', 'options', 'trace']
export function OperationsEditor({ value, onChange, readOnly, onValidity }: {
  value: unknown; onChange: (value: unknown) => void; readOnly: boolean
  onValidity: (label: string, invalid: boolean) => void
}) {
  const t = useMessages(agreementsMessages)
  const doc = object(value), paths = object(doc.paths)
  const [path, setPath] = useState('/login')
  const [method, setMethod] = useState('post')
  const update = (oldPath: string, verb: string, op: Record<string, unknown>) =>
    onChange({ ...doc, paths: { ...paths, [oldPath]: { ...object(paths[oldPath]), [verb]: op } } })
  return <section className="space-y-3" aria-label={t('httpOperations')}>
    <h3 className="text-sm font-semibold">{t('httpOperations')}</h3>
    {Object.entries(paths).flatMap(([url, item]) => methods.flatMap(verb => {
      const raw = object(item)[verb]
      if (raw === undefined) return []
      const op = object(raw)
      return [<article key={`${url}:${verb}`} className="space-y-2 rounded-xl border border-border p-4">
        <strong><Ltr>{verb.toUpperCase()} {url}</Ltr></strong>
        {!readOnly && <OperationAddress path={url} method={verb} occupied={(p, m) =>
          object(paths[p])[m] !== undefined && !(p === url && m === verb)} onMove={(p, m) => {
          const oldItem = { ...object(item) }; delete oldItem[verb]
          const nextPaths = { ...paths }
          if (Object.keys(oldItem).length === 0) delete nextPaths[url]; else nextPaths[url] = oldItem
          nextPaths[p] = { ...object(nextPaths[p]), [m]: op }
          onChange({ ...doc, paths: nextPaths })
        }} />}
        <p className="text-xs text-faint-foreground">{t('operationId', { id: String(op['x-shadows-operation-id'] ?? t('identityMissing')) })}</p>
        <label className="block text-sm">{t('description')}<textarea dir="auto" className={cn(fieldClass, 'mt-1 block')}
          aria-label={t('opDescription', { verb, url })} disabled={readOnly} value={String(op.description ?? '')}
          onChange={e => update(url, verb, { ...op, description: e.target.value })} /></label>
        {(['parameters', 'requestBody', 'responses', 'security'] as const).map(field => <JsonField
          key={field} label={t(({ parameters: 'opParameters', requestBody: 'opRequestBody', responses: 'opResponses', security: 'opSecurity' } as const)[field], { verb, url })} value={op[field]}
          onValidity={onValidity}
          disabled={readOnly} onChange={v => update(url, verb, { ...op, [field]: v })} />)}
        {!readOnly && <Button size="sm" variant="outline" onClick={() => {
          const next = { ...object(item) }; delete next[verb]
          const remaining = { ...paths }
          if (Object.keys(next).length === 0) delete remaining[url]; else remaining[url] = next
          onChange({ ...doc, paths: remaining })
        }}>{t('removeOperation')}</Button>}
      </article>]
    }))}
    {!readOnly && <div className="flex flex-wrap gap-2">
      <select className={cn(fieldClass, 'w-auto')} aria-label={t('newOperationMethod')} dir="ltr" value={method} onChange={e => setMethod(e.target.value)}>
        {methods.map(m => <option key={m}>{m}</option>)}</select>
      <input className={cn(fieldClass, 'w-auto min-w-0 flex-1 font-mono')} dir="ltr" aria-label={t('newOperationPath')} value={path}
        onChange={e => setPath(e.target.value)} />
      <Button variant="outline" disabled={!path.startsWith('/') || object(paths[path])[method] !== undefined}
        onClick={() => update(path, method, { 'x-shadows-operation-id': crypto.randomUUID(),
          responses: { '200': { description: 'Successful response' } } })}>{t('addOperation')}</Button>
    </div>}
    <JsonField label={t('sharedSecurity')} value={doc.security} disabled={readOnly} onValidity={onValidity}
      onChange={security => onChange({ ...doc, security })} />
    <JsonField label={t('reusableComponents')} value={doc.components} disabled={readOnly} onValidity={onValidity}
      onChange={components => onChange({ ...doc, components })} />
  </section>
}
function OperationAddress({ path, method, occupied, onMove }: {
  path: string; method: string; occupied: (path: string, method: string) => boolean;
  onMove: (path: string, method: string) => void
}) {
  const t = useMessages(agreementsMessages)
  const [nextPath, setPath] = useState(path), [nextMethod, setMethod] = useState(method)
  return <div className="flex flex-wrap gap-2">
    <select className={cn(fieldClass, 'w-auto')} aria-label={t('operationMethod', { method, path })} dir="ltr" value={nextMethod} onChange={e => setMethod(e.target.value)}>
      {methods.map(m => <option key={m}>{m}</option>)}</select>
    <input className={cn(fieldClass, 'w-auto min-w-0 flex-1 font-mono')} dir="ltr" aria-label={t('operationPath', { method, path })} value={nextPath}
      onChange={e => setPath(e.target.value)} />
    <Button size="sm" variant="outline" disabled={!nextPath.startsWith('/') || occupied(nextPath, nextMethod) ||
      (nextPath === path && nextMethod === method)} onClick={() => onMove(nextPath, nextMethod)}>{t('changeAddress')}</Button>
  </div>
}
function JsonField({ label, value, onChange, disabled, onValidity }: {
  label: string; value: unknown; onChange: (v: unknown) => void; disabled: boolean
  onValidity: (label: string, invalid: boolean) => void
}) {
  const t = useMessages(agreementsMessages)
  const [error, setError] = useState('')
  const [draft, setDraft] = useState<string | null>(null)
  return <label className="block text-sm">{label}
    <textarea dir="ltr" className={cn(fieldClass, 'mt-1 block min-h-16 font-mono text-xs')}
      aria-label={label} disabled={disabled} value={draft ?? JSON.stringify(value ?? null, null, 2)}
      onChange={e => {
        setDraft(e.target.value)
        try { onChange(JSON.parse(e.target.value)); setError(''); onValidity(label, false) }
        catch { setError(t('enterValidJson')); onValidity(label, true) }
      }} />
    {error && <span role="alert">{error}</span>}
  </label>
}
