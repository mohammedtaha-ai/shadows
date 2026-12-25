// One job: a project's settings for where its agents write.

import { useQuery } from '@tanstack/react-query'
import { type WorkModes, workModesQuery } from '@/api/work-modes'
import { SkeletonContent } from '@/components/ui/skeleton'
import { useMessages } from '@/i18n'
import { ReadLine } from '../read-line'
import { CopiesForm } from './copies-form'
import { DirectList } from './direct-list'
import { ModeChoice } from './mode-choice'
import { RulesForm } from './rules-form'
import { settingsMessages } from './settings-messages'

const ROLES = { executor: 'role_executor', planner: 'role_planner', designer: 'role_designer' } as const
const isRole = (role: string): role is keyof typeof ROLES => role in ROLES

export function WorkSettings({ projectId }: { projectId: string }) {
  const t = useMessages(settingsMessages)
  const read = useQuery(workModesQuery(projectId))
  return (
    <div className="space-y-8">
      {read.isPending ? <SkeletonContent label={t('reading')} layout="form" /> : <ReadLine read={read} unread={t('unread')} />}
      {read.data !== undefined && <Parts projectId={projectId} modes={read.data} />}
    </div>
  )
}

function Parts({ projectId, modes }: { projectId: string; modes: WorkModes }) {
  const t = useMessages(settingsMessages)
  const own = [{ mode: 'isolated', label: t('isolated') }, { mode: 'autonomous', label: t('autonomous') }] as const
  const used = modes.set === 'autonomous' || modes.roles.some(role => role.set === 'autonomous')
  return <>
    <section className="space-y-4">
      <ModeChoice projectId={projectId} role={null} title={t('modeTitle')} set={modes.set} inForce={modes.in_force}
        choices={[{ ...own[0], about: t('isolatedAbout') }, { ...own[1], about: t('autonomousAbout') }]} />
      {modes.roles.length > 0 && <div className="space-y-3">
        <h2 className="text-sm font-semibold">{t('roleTitle')}</h2>
        {modes.roles.map(role => <ModeChoice key={role.role} projectId={projectId} role={role.role} set={role.set} inForce={role.in_force}
          title={isRole(role.role) ? t(ROLES[role.role]) : role.role} choices={[{ mode: null, label: t('asProject') }, ...own]} />)}
      </div>}
      <p className="text-xs text-muted-foreground">{t('after')} {t('notSeparated')}</p>
    </section>
    <DirectList projectId={projectId} grants={modes.direct} />
    <RulesForm projectId={projectId} saved={modes.policy} used={used} />
    <CopiesForm projectId={projectId} copies={modes.copies} />
  </>
}
