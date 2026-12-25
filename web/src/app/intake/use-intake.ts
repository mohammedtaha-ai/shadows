// One job: the intake's writes, each safe to press again.
import { chooseIntake, intakeKey, skipIntake, startIntake, stopIntake, type IntakeChoice, type ReaderChoice } from '@/api/intake'
import { useCommand } from '../structures/use-command'

export function useStartIntake(projectId: string) {
  return useCommand((id, { reader }: { reader?: ReaderChoice }) => startIntake(projectId, id, reader), intakeKey(projectId))
}
export function useStopIntake(projectId: string) {
  return useCommand((id) => stopIntake(projectId, id), intakeKey(projectId))
}
export function useSkipIntake(projectId: string) {
  return useCommand((id) => skipIntake(projectId, id), intakeKey(projectId))
}
export function useChooseIntake(projectId: string, done: () => void) {
  // A choice of structure changes the project's structure too.
  return useCommand((id, { choice, structure }: { choice: IntakeChoice; structure?: string }) =>
    chooseIntake(projectId, id, choice, structure), ['projects', projectId, 'design'], done)
}
