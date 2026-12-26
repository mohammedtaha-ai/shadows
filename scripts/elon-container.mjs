// Run a single reviewed public JS fixture without mounting the host project.
import {spawnSync} from 'node:child_process'
import {existsSync, lstatSync, readFileSync, writeFileSync} from 'node:fs'
import {basename} from 'node:path'

const [flag,entry,output]=process.argv.slice(2)
if(flag!=='--reviewed-public'||!entry||!output?.endsWith('.elon-checks.json')||
   !/^[\w.-]+\.[cm]?js$/i.test(basename(entry))||existsSync(output))
  throw Error('Expected --reviewed-public <reviewed file> <new report.elon-checks.json>')
const stat=lstatSync(entry)
if(!stat.isFile()||stat.nlink!==1||stat.size>512*1024)throw Error('Use one regular file up to 512 KiB')
const source=readFileSync(entry,'utf8')
const local=new URL('./behavior.ts',import.meta.url)
const moduleUrl=existsSync(local)?local:new URL('../web/src/app/project-state/behavior.ts',import.meta.url)
const {recommend,verifyReport}=await import(moduleUrl.href)
const family=recommend(source)
if(!family)throw Error('No unique contract')
const opts={windowsHide:true,encoding:'utf8',timeout:30000,maxBuffer:1024*1024}
const endpoint=spawnSync('docker',['context','inspect','--format','{{.Endpoints.docker.Host}}'],opts).stdout?.trim()
if(process.env.DOCKER_HOST||!(endpoint?.startsWith('npipe:////./pipe/')||endpoint?.startsWith('unix:///')))
  throw Error('A local Docker context is required')
const image=spawnSync('docker',['image','inspect','node:24-alpine','--format','{{.Id}}'],opts).stdout?.trim()
if(!/^sha256:[a-f0-9]{64}$/.test(image))throw Error('Local node:24-alpine image required')
const boot=`
  const fs=require('node:fs')
  const bundle=JSON.parse(fs.readFileSync(0,'utf8'))
  for(const name of ['behavior.ts','elon-probe.mjs','sample.js'])fs.writeFileSync(name,bundle[name])
  require('node:child_process').execFileSync(process.execPath,['elon-probe.mjs','--reviewed-public','auto','sample.js','run.elon-checks.json'],{timeout:18000})
  process.stdout.write(fs.readFileSync('run.elon-checks.json'))
`
const child=spawnSync('docker',['run','--rm','--pull=never','-i','--network','none','--read-only',
  '--user','1000:1000','--cap-drop','ALL','--security-opt','no-new-privileges','--pids-limit','48',
  '--memory','256m','--cpus','1','--tmpfs','/tmp:rw,noexec,nosuid,nodev,size=8m','-w','/tmp',
  '--entrypoint','node',image,'-e',boot],{...opts,input:JSON.stringify({
    'sample.js':source,'behavior.ts':readFileSync(moduleUrl,'utf8'),
    'elon-probe.mjs':readFileSync(new URL('./elon-probe.mjs',import.meta.url),'utf8')
  })})
if(child.status!==0)throw Error('Isolated probe failed. Check Docker and the reviewed sample.')
const report=JSON.parse(child.stdout)
if(report.family!==family||report.source!=='sample.js')throw Error('Invalid result')
const summary=await verifyReport('run.elon-checks.json',child.stdout,new Map([['sample.js',source]]))
report.source=basename(entry)
writeFileSync(output,JSON.stringify(report),{flag:'wx'})
console.log(image,family,summary.total,summary.mismatches,summary.errors)
