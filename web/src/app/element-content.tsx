// One job: one revision of a design element as text: columns, links, steps or reasons.
import { tr } from '@/i18n'
import type { DesignElement } from '@/api/project-state'

export function ElementContent({ element, names }: {
  element: DesignElement
  /** An element id's name, when the caller knows it; the id is shown otherwise. */
  names?: (id: string) => string | undefined
}) {
  const name = (id: string) => names?.(id) ?? id
  const content = element.content
  return (
    <div className="space-y-2 text-xs">
      {element.deleted && <p className="text-destructive-foreground">{tr('common.deletedInThisRevision')}</p>}
      <p dir="auto">{content.purpose}</p>
      {content.kind === 'table' ? (
        <table aria-label={tr('common.columns', { content: content.name })} className="w-full border-collapse text-lead">
          <thead className="text-muted-foreground">
            <tr>
              <th className="pe-3 font-medium">{tr('common.name')}</th>
              <th className="pe-3 font-medium">{tr('common.type')}</th>
              <th className="pe-3 font-medium">{tr('common.meaning')}</th>
              <th className="pe-3 font-medium">{tr('common.key')}</th>
              <th className="font-medium">{tr('common.references')}</th>
            </tr>
          </thead>
          <tbody>
            {content.columns.map(column => (
              <tr key={column.name} className="align-top">
                <td dir="auto" className="pe-3 font-mono">{column.name}</td>
                <td className="pe-3 font-mono">{column.type_name}</td>
                <td dir="auto" className="pe-3">{column.meaning}</td>
                <td className="pe-3">{column.primary_key ? tr('common.primaryKey') : ''}</td>
                <td dir="auto">
                  {column.references != null ? `→ ${name(column.references.table)}.${column.references.column}` : ''}
                </td>
              </tr>
            ))}
          </tbody>
        </table>
      ) : content.kind === 'flow' ? (
        <>
          <p dir="auto">{content.actor}: {content.trigger}</p>
          <ol aria-label={tr('common.steps')} className="list-decimal ps-4">
            {content.steps.map((step, index) => <li key={index} dir="auto">{step}</li>)}
          </ol>
          {(content.rules ?? []).map(rule => <p key={rule} dir="auto">{tr('common.rule', { rule })}</p>)}
          {(content.errors ?? []).map(error => <p key={error.when} dir="auto">{error.when}: {error.then}</p>)}
          {[[tr('common.reads'), content.reads], [tr('common.writes'), content.writes], [tr('common.screens'), content.screens]].map(([label, ids]) =>
            Array.isArray(ids) && ids.length > 0 && <p key={String(label)} dir="auto">{label}: {ids.map(name).join(', ')}</p>)}
        </>
      ) : content.kind === 'technology' ? (
        <>
          <p dir="auto">{content.role}{content.version != null && ` · ${content.version}`}{content.licence != null && ` · ${content.licence}`}</p>
          {(content.why ?? '') !== '' && <p dir="auto">{content.why}</p>}
        </>
      ) : (
        <>
          {content.route != null && <p dir="auto">{tr('common.route', { route: content.route })}</p>}
          {(content.leads_to ?? []).length > 0 && (
            <div>
              <p className="text-muted-foreground">{tr('common.leadsTo')}</p>
              <ul aria-label={tr('common.leadsTo')} className="list-disc ps-4">
                {(content.leads_to ?? []).map((link, index) => (
                  <li key={`${link.screen}:${index}`} dir="auto">{tr('common.when', { screen: name(link.screen), when: link.when })}</li>
                ))}
              </ul>
            </div>
          )}
        </>
      )}
    </div>
  )
}
