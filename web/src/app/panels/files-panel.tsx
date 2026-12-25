// One job: the project's files beside the page: the list, or the file opened from it.
import { useMemo, useState } from 'react'
import { FilePane } from '@/app/editor'
import { FileList } from './file-list'
import { filesState, type FilesState } from './files-state'
import type { PanelProps } from './panel'
import { usePanels } from './panels-context'
import { useFreshFolder } from './use-fresh-folder'
import { WhatForLink } from './what-for-link'

export function FilesPanel({ context: { projectId, project }, state: saved, onState }: PanelProps<FilesState>) {
  const { openFile, closeFile, arrived } = usePanels()
  const state = useMemo(() => filesState(saved), [saved])
  const [filter, setFilter] = useState('')
  const [sent, setSent] = useState(false)
  useFreshFolder(projectId)
  const { file } = state
  if (file === undefined || project.directory == null) return (
    <FileList projectId={projectId} state={state} onState={onState} filter={filter} onFilter={setFilter} focus={sent} onOpen={path => openFile({ path })} />
  )
  const showFolder = (path: string) => {
    const folders = path.split('/').map((_, index, parts) => parts.slice(0, index + 1).join('/'))
    setFilter('')
    setSent(true)
    onState({ open: [...new Set([...state.open, ...folders])], chosen: path })
  }
  return (
    <FilePane key={JSON.stringify([projectId, file.path, file.at])} projectId={projectId} directory={project.directory} open={file} arrived={arrived === file.at}
      onView={view => onState({ ...state, file: { ...file, view } })} onClose={closeFile} onFolder={showFolder}>
      <WhatForLink projectId={projectId} path={file.path} icon />
    </FilePane>
  )
}
