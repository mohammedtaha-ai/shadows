// One job: telling a thing by its project and its kind alone, for whoever may see the screen.
import { projectName, useMarkName, useStandingWords } from '@/app/home'
import { useMessages } from '@/i18n'
import { newsMessages } from './messages'
import type { NewsItem } from './news'

/** Plain text has no `bdi`: a name keeps its own direction between these two marks. */
const isolated = (name: string) => `\u2068${name}\u2069`

/** How many a notification of several names before it counts the rest. */
const NAMED = 3

export function useNewsWords() {
  const t = useMessages(newsMessages)
  const words = useStandingWords()
  const markName = useMarkName()

  const kind = ({ project, row }: NewsItem): string => {
    switch (row.list) {
      case 'waiting': return words.waits(row.item.kind, row.item.held != null)
      case 'stopped': return markName({ waiting: [], stopped: [{ project, item: row.item }], working: [], unread: [] }) ?? ''
      case 'unsettled': return words.unsettled(row.item.kind)
    }
  }
  const name = (item: NewsItem) => isolated(projectName(item.project))
  const line = (item: NewsItem) => t('one', { project: name(item), kind: kind(item) })
  /** What the person allowed to be named; a request without a title has none to add. */
  const titled = (item: NewsItem, titles: boolean) => titles && item.row.item.title !== '' ? isolated(item.row.item.title) : ''

  return (items: readonly NewsItem[], { titles }: { titles: boolean }): { title: string; body: string } => {
    const [first] = items
    if (first === undefined) return { title: '', body: '' }
    if (items.length === 1) return { title: line(first), body: titled(first, titles) }
    const projects = new Set(items.map(item => item.project.project_id)).size
    const lines = [...new Set(items.map(item => [line(item), titled(item, titles)].filter(Boolean).join('\n')))]
    return {
      title: projects === 1 ? t('manyHere', { n: items.length, project: name(first) }) : t('many', { n: items.length, projects }),
      body: [...lines.slice(0, NAMED), ...lines.length > NAMED ? [t('andMore', { n: lines.length - NAMED })] : []].join('\n'),
    }
  }
}
