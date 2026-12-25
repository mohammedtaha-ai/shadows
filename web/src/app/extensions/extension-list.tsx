import { useMutation, useQueryClient } from '@tanstack/react-query'
import { useRef, useState } from 'react'
import { invalidateLibraryViews, removeExtension, type ExtensionKind, type Item, type McpItem } from '@/api/extensions'
import { attemptFor, type Attempt } from '@/api/command-id'
import type { Tried } from '@/api/item-trials'
import { Button } from '@/components/ui/button'
import { ConfirmPanel } from '../confirm-panel'
import { useCoreWords } from '../core-words'
import { useMessages } from '@/i18n'
import { pluginsMessages } from './plugins-messages'
import { trialMessages } from './trial-messages'
import { TriedLine } from './tried-line'

export function ExtensionList({ kind, items, tried, onEdit, onOpen }: {
  kind: ExtensionKind
  items: (Item | McpItem)[]
  /** What trying an item here gave, by its id. */
  tried?: Record<string, Tried>
  onEdit?: (item: McpItem) => void
  /** Opens an item's page; an MCP server has none. */
  onOpen?: (id: string) => void
}) {
  const client = useQueryClient()
  const t = useMessages(pluginsMessages)
  const core = useCoreWords()
  const words = useMessages(trialMessages)
  const [confirming, setConfirming] = useState<{ kind: ExtensionKind; id: string } | null>(null)
  const attempts = useRef(new Map<string, Attempt>())
  const locked = useRef(false)
  const remove = useMutation({ retry: false,
    mutationFn: ({ kind, id }: { kind: ExtensionKind; id: string }) => {
      const key = `${kind}:${id}`
      const attempt = attemptFor(attempts.current.get(key) ?? null, { kind, id })
      attempts.current.set(key, attempt)
      return removeExtension(attempt.commandId, kind, id)
    },
    onSuccess: async (_, input) => {
      attempts.current.delete(`${input.kind}:${input.id}`)
      await invalidateLibraryViews(client)
      setConfirming(null)
    },
    onSettled: () => { locked.current = false },
  })
  if (!items.length) return <p>{kind === 'plugin' ? t('noPlugins') : kind === 'skill' ? t('noSkills') : t('noMcp')}</p>
  return (
    <ul className="space-y-3">
      {items.map(item => (
        <li key={item.id} className="surface-panel space-y-3 rounded-xl p-3">
          <div className="flex items-center gap-3">
            <div className="min-w-0 flex-1">
              <h3 className="font-medium">{onOpen === undefined ? item.name : (
                <button
                  type="button"
                  aria-label={words('openItem', { name: item.name })}
                  onClick={() => onOpen(item.id)}
                  className="rounded underline-offset-4 outline-none hover:underline focus-visible:ring-3 focus-visible:ring-ring/50"
                >
                  {item.name}
                </button>
              )}</h3>
              <p className="truncate text-sm text-muted-foreground" title={core.about(item)}>
                <bdi>{core.about(item)}</bdi>
              </p>
              <TriedLine tried={tried?.[item.id]} />
              {'bundled' in item && item.bundled && (
                <p className="text-xs text-muted-foreground">{t('bundled')}</p>
              )}
            </div>
            {kind === 'mcp' && 'transport' in item && (
              <Button
                type="button"
                variant="outline"
                disabled={remove.isPending}
                onClick={() => onEdit?.(item)}
              >
                {t('edit')}
              </Button>
            )}
            <Button
              type="button"
              variant="outline"
              disabled={remove.isPending || confirming?.kind === kind && confirming.id === item.id}
              onClick={() => { remove.reset(); setConfirming({ kind, id: item.id }) }}
            >
              {t('remove')}
            </Button>
          </div>
          {confirming?.kind === kind && confirming.id === item.id && (
            <ConfirmPanel
              question={<>{t('removeBefore')}<bdi>{item.name}</bdi>{t('removeAfter')}</>}
              error={remove.error}
              confirmLabel={t('remove')}
              pending={remove.isPending}
              cancelDisabledWhilePending
              onCancel={() => setConfirming(null)}
              onConfirm={() => {
                if (locked.current) return
                locked.current = true; remove.mutate({ kind, id: item.id })
              }}
              presentation={{
                kind: 'inline',
                ariaLabel: t('removeNamed', { name: item.name }),
                className: 'space-y-3 rounded-lg border border-destructive-border p-3',
              }}
            />
          )}
        </li>
      ))}
    </ul>
  )
}
