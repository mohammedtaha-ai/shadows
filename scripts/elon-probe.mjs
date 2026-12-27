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
  throw Error('Expected --reviewed-public <auto|'+families.join('|')+'> <reviewed file> <new report.elon-checks.json>')
const stat=lstatSync(entry)
if(!stat.isFile()||stat.nlink!==1||stat.size>512*1024)throw Error('Use a regular single source file up to 512 KiB')
const source=readFileSync(entry)
const family=mode==='auto'?recommend(source.toString()):mode
if(!family)throw Error('No unique contract. Review the API before selecting a specific probe.')
const digest=createHash('sha256').update(source).digest('hex')
const dir=mkdtempSync(join(tmpdir(),'elon-probe-'))
try{
  const file=['events','lines','duration','capital','final-eol','occurrences'].includes(family)?'entry.mjs':'entry.cjs'
  writeFileSync(join(dir,file),source)
  copyFileSync(modulePath,join(dir,'behavior.ts'))
  writeFileSync(join(dir,'run.mjs'),`
    import {exercise} from './behavior.ts'
    import {posix} from 'node:path'
    import * as api from './${file}'
    const family=process.argv[2]
    const call={
      'json-equality':input=>{
        const [left,right]=JSON.parse(input)
        const compare=api.dequal??api.default
        return compare(left,right)
      },
      'svg-box':x=>{
        const {width,height}=api.default.calculate(Buffer.from('<svg viewBox="'+x+'"></svg>'))
        return width+'x'+height
      },
      'suffix-range':n=>{
        const ranges=api.default(8,'bytes=-'+n)
        if(ranges===-1||ranges===-2)return 'rejected'
        if(!Array.isArray(ranges)||ranges.length!==1)throw Error()
        return ranges[0].start+'-'+ranges[0].end
      },
      events:x=>{
        const seen=[]
        const parser=api.createParser({onEvent:event=>seen.push(event.data)})
        for(const chunk of JSON.parse(x))parser.feed(chunk)
        return seen.length===1?seen[0]:'wrong event count'
      },
      capital:x=>api.capitalCase(x,{locale:false}),
      'final-eol':x=>api.default(x),
      occurrences:x=>String(api.ccount(x,'a')),
      literal:x=>api.default(Object.assign(['left','right'],{raw:['left','right']}),x),
      'css-text':x=>api.default('content:"'+x+'"')[0].value,
      position:x=>{
        const c=new api.LinesAndColumns(x)
        const n=x.length-3
        const loc={line:0,column:n}
        const index=c.indexForLocation(loc)
        if(index===null)return 'consistent'
        const back=c.locationForIndex(index)
        return back?.line===0&&back?.column===n?'consistent':'alias'
      },
      url:x=>{
        if(typeof api.default!=='function')throw Error()
        try{return api.default(x)}
        catch(error){if(error instanceof URIError)return 'URIError';throw error}
      },
      html:x=>api.default(x),
      duration:x=>{
        const {days,hours,minutes,seconds,milliseconds,microseconds,nanoseconds}=api.default(x)
        if(![days,hours,minutes,seconds,milliseconds,microseconds,nanoseconds].every(Number.isInteger))throw Error()
        if(microseconds!==0||nanoseconds!==0)return 'fraction'
        return String((((days*24+hours)*60+minutes)*60+seconds)*1000+milliseconds)
      },
      path:x=>{
        const p=api.default,parsed=p.parse(x)
        if(typeof parsed.base!=='string'||typeof parsed.ext!=='string'||typeof parsed.name!=='string')throw Error()
        const reference=posix.parse(x)
        const matches=Object.keys(reference).every(key=>reference[key]===parsed[key])
        return matches&&p.basename(x)===posix.basename(x)&&p.extname(x)===posix.extname(x)?'matches-node':'differs'
      },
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
