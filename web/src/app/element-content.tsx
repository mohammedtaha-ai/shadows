// One job: one revision of a design element as text: columns, links, steps or reasons.
import type { DesignElement } from '@/api/project-state'
import { Ltr, useMessages } from '@/i18n'
import { designMessages } from './design-messages'

export function ElementContent({ element, names }: {
  element: DesignElement
  /** An element id's name, when the caller knows it; the id is shown otherwise. */
  names?: (id: string) => string | undefined
}) {
  const t = useMessages(designMessages)
  const name = (id: string) => names?.(id) ?? id
  const content = element.content
  return (
    <div className="space-y-2 text-xs">
      {element.deleted && <p className="text-destructive-foreground">{t('deletedInRevision')}</p>}
      <p dir="auto">{content.purpose}</p>
      {content.kind === 'table' ? (
        <table aria-label={t('columnsOf', { name: content.name })} className="w-full border-collapse text-start">
          <thead className="text-muted-foreground">
            <tr>
              <th className="pe-3 font-medium">{t('columnName')}</th>
              <th className="pe-3 font-medium">{t('columnType')}</th>
              <th className="pe-3 font-medium">{t('columnMeaning')}</th>
              <th className="pe-3 font-medium">{t('columnKey')}</th>
              <th className="font-medium">{t('columnReferences')}</th>
            </tr>
          </thead>
          <tbody>
            {content.columns.map(column => (
              <tr key={column.name} className="align-top">
                <td dir="ltr" className="pe-3 font-mono">{column.name}</td>
                <td dir="ltr" className="pe-3 font-mono">{column.type_name}</td>
                <td dir="auto" className="pe-3">{column.meaning}</td>
                <td className="pe-3">{column.primary_key ? t('primaryKey') : ''}</td>
                <td dir="ltr">
                  {column.references != null ? `→ ${name(column.references.table)}.${column.references.column}` : ''}
                </td>
              </tr>
            ))}
          </tbody>
        </table>
      ) : content.kind === 'flow' ? (
        <>
          <p dir="auto">{content.actor}: {content.trigger}</p>
          <ol aria-label={t('flowSteps')} className="list-decimal ps-4">
            {content.steps.map((step, index) => <li key={index} dir="auto">{step}</li>)}
          </ol>
          {(content.rules ?? []).map(rule => <p key={rule} dir="auto">{t('flowRule', { rule })}</p>)}
          {(content.errors ?? []).map(error => <p key={error.when} dir="auto">{error.when}: {error.then}</p>)}
          {([['flowReads', content.reads], ['flowWrites', content.writes], ['areaScreens', content.screens]] as const).map(([label, ids]) =>
            ids !== undefined && ids.length > 0 && <p key={label}>{t(label)}: <bdi>{ids.map(name).join(', ')}</bdi></p>)}
        </>
      ) : content.kind === 'technology' ? (
        <>
          <p dir="auto">{content.role}{content.version != null && ` · ${content.version}`}{content.licence != null && ` · ${content.licence}`}</p>
          {(content.why ?? '') !== '' && <p dir="auto">{content.why}</p>}
        </>
      ) : (
        <>
          {content.route != null && <p dir="auto">{t('route', { route: '' })}<Ltr>{content.route}</Ltr></p>}
          {(content.leads_to ?? []).length > 0 && (
            <div>
              <p className="text-muted-foreground">{t('leadsTo')}</p>
              <ul aria-label={t('leadsTo')} className="list-disc ps-4">
                {(content.leads_to ?? []).map((link, index) => (
                  <li key={`${link.screen}:${index}`}>{t('leadsToWhen', { screen: `\u2068${name(link.screen)}\u2069`, when: `\u2068${link.when}\u2069` })}</li>
                ))}
              </ul>
            </div>
          )}
        </>
      )}
    </div>
  )
}
