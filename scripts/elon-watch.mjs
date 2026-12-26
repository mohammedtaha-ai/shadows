// Optional portable Windows launcher. Only abnormal process termination is recorded.
import {spawn} from 'node:child_process'
import {mkdir, writeFile} from 'node:fs/promises'
import {randomUUID} from 'node:crypto'
import {join, dirname} from 'node:path'
import {fileURLToPath,pathToFileURL} from 'node:url'

export async function watch(exe, args, data) {
  const {code,kind} = await new Promise(resolve => {
    const child = spawn(exe,args,{cwd:dirname(exe),stdio:'ignore',windowsHide:true})
    child.once('error',()=>resolve({code:null,kind:'launch-failed'}))
    child.once('exit',(code,signal)=>resolve({code,kind:signal?'interrupted':'nonzero-exit'}))
  })
  if (code === 0) return 0
  const dir = join(data,'diagnostics')
  await mkdir(dir,{recursive:true})
  const report = {format:'elon-local-exit/v1',at:new Date().toISOString(),kind,code}
  await writeFile(join(dir,randomUUID()+'.json'),JSON.stringify(report),{flag:'wx',mode:0o600})
  return 1
}
if (process.argv[1] && pathToFileURL(process.argv[1]).href === import.meta.url) {
  if (!process.env.LOCALAPPDATA) throw Error('LOCALAPPDATA required')
  const root=join(process.env.LOCALAPPDATA,'ElonAuditRC')
  process.env.AYLUL_DATA_DIR=join(root,'AYLUL')
  process.env.CLAUDE_CONFIG_DIR=join(root,'Claude')
  delete process.env.AYLUL_SIDECAR
  delete process.env.AYLUL_HOOK_EXE
  for (const dir of [process.env.AYLUL_DATA_DIR, process.env.CLAUDE_CONFIG_DIR]) await mkdir(dir,{recursive:true})
  process.exitCode=await watch(fileURLToPath(new URL('./shadows-desktop.exe',import.meta.url)),[],root)
}
