// One job: what the files panel keeps for a session: the folders open, the row stood on, the file shown.
import type { OpenFile } from '@/app/editor'

export interface FilesState {
  readonly open: readonly string[]
  /** The row last chosen, found again when the list comes back. */
  readonly chosen?: string
  readonly file?: OpenFile
}

const isObject = (value: unknown): value is Record<string, unknown> => typeof value === 'object' && value !== null

/** The state as this version reads it: a browser can hold one an earlier version wrote. */
export function filesState(saved: unknown): FilesState {
  if (!isObject(saved)) return { open: [] }
  const { open, chosen, file } = saved
  return {
    open: Array.isArray(open) ? open.filter(path => typeof path === 'string') : [],
    chosen: typeof chosen === 'string' ? chosen : undefined,
    file: isObject(file) && typeof file.path === 'string' && typeof file.at === 'number' ? file as unknown as OpenFile : undefined,
  }
}
