// Only for reviewed, dependency-free public JS fixtures. A child process is not a VM.
import { createHash } from 'node:crypto'
import { copyFileSync, existsSync, lstatSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { basename, join } from 'node:path'
import { spawnSync } from 'node:child_process'
import { fileURLToPath, pathToFileURL } from 'node:url'

const local=fileURLToPath(new URL('./behavior.ts',import.meta.url))
const modulePath=existsSync(local)?local:fileURLToPath(new URL('../web/src/app/project-state/behavior.ts',import.meta.url))
const {analyze,recommend,families}=await import(pathToFileURL(modulePath).href)
const [flag,mode,entry,output]=process.argv.slice(2)
if(flag!=='--reviewed-public'||!['auto',...families].includes(mode)||!entry||!output||
   !/^[\w.-]+\.[cm]?js$/i.test(basename(entry))||!output.endsWith('.elon-checks.json'))
  throw Error('Expected --reviewed-public <auto|count|stable|numeric|lines|decimal> <reviewed file> <new report.elon-checks.json>')
const stat=lstatSync(entry)
if(!stat.isFile()||stat.nlink!==1||stat.size>512*1024)throw Error('Use a regular single source file up to 512 KiB')
const source=readFileSync(entry)
const family=mode==='auto'?recommend(source.toString()):mode
if(!family)throw Error('No unique contract. Review the API before selecting a specific probe.')
const digest=createHash('sha256').update(source).digest('hex')
const dir=mkdtempSync(join(tmpdir(),'elon-probe-'))
try{
  const file=family==='lines'?'entry.mjs':'entry.cjs'
  writeFileSync(join(dir,file),source)
  copyFileSync(modulePath,join(dir,'behavior.ts'))
  writeFileSync(join(dir,'run.mjs'),`
    import {exercise} from './behavior.ts'
    import * as api from './${file}'
    const family=process.argv[2]
    const call={
      count:x=>api.default(x,{long:true}),
      stable:x=>api.default.singular(x),
      lines:x=>api.trimLines(x),
      numeric:x=>api.default(x),
      decimal:x=>api.default.format(x,{unit:'KB',decimalPlaces:6,fixedDecimals:false})
    }[family]
    process.stdout.write(JSON.stringify(exercise(family,call)))
  `)
  const child=spawnSync(process.execPath,['--permission','--allow-fs-read=.','--max-old-space-size=96','run.mjs',family],{
    cwd:dir,env:process.platform==='win32'?{SystemRoot:process.env.SystemRoot}:{},windowsHide:true,timeout:12000,maxBuffer:512*1024
  })
  if(child.status!==0)throw Error('Probe did not complete. Check the reviewed file and contract.')
  const rows=JSON.parse(child.stdout.toString())
  const summary=analyze(rows)
  writeFileSync(output,JSON.stringify({format:'elon-checks/v1',source:basename(entry),digest,family,rows}),{flag:'wx'})
  console.log(family,JSON.stringify(summary))
}finally{
  rmSync(dir,{recursive:true,force:true})
}
