// One job: opening one of the project's files from wherever its path is written.
//
// The side panel answers it. A page that shows a path asks here, so it needs to know neither the panel
// nor whether the path is one the editor may open.

import { createContext, useCallback, useContext } from 'react'

export interface FilePlace {
  /** Relative to the project's folder, with '/'. */
  readonly path: string
  readonly line?: number
}

export interface FileOpener {
  /** The project's folder, as Core gives it. */
  readonly directory: string
  open(place: FilePlace): void
}

/** Null where no project with a folder is open. */
export const FileOpenerContext = createContext<FileOpener | null>(null)

const DRIVE = /^[A-Za-z]:\//

/** `path` as the project's folder names it; null for one outside the folder. */
export function inProject(directory: string, path: string): string | null {
  const plain = path.replaceAll('\\', '/')
  if (!plain.startsWith('/') && !DRIVE.test(plain)) {
    const parts = plain.split('/').filter(part => part !== '' && part !== '.')
    return parts.length === 0 || parts.includes('..') ? null : parts.join('/')
  }
  const root = `${directory.replaceAll('\\', '/').replace(/\/+$/, '')}/`
  // Windows holds one file under every case of its name.
  const same = DRIVE.test(root) ? plain.toLowerCase().startsWith(root.toLowerCase()) : plain.startsWith(root)
  return same ? inProject(directory, plain.slice(root.length)) : null
}

/** A file of the open project. */
export interface ProjectPath {
  /** As the project's folder names it, however it was written. */
  readonly path: string
  open(): void
}

/** Answers the project's file at a path, or null when it is not one of the open project's. */
export function useFileOpener(): (path: string, line?: number) => ProjectPath | null {
  const opener = useContext(FileOpenerContext)
  return useCallback((written, line) => {
    const path = opener === null ? null : inProject(opener.directory, written)
    return opener === null || path === null ? null : { path, open: () => opener.open({ path, line }) }
  }, [opener])
}
