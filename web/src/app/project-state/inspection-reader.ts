import { inspectionFile, inspectionPage } from '@/api/code'
import { inspectSources, type Source } from './inspection'
import { recommend, verifyReport } from './behavior'

const isReport=(path:string)=>path.endsWith('.elon-checks.json')

export async function readProject(id: string, signal: AbortSignal, progress: (n:number,total:number)=>void) {
  let after: string | undefined
  let generation: number | undefined
  const files:string[]=[]
  for(let page=0;page<50;page++){
    const result = await inspectionPage(id, signal, after)
    if(result.state!=='ready' || (generation!==undefined && generation!==result.generation)) throw Error()
    generation=result.generation
    for(const entry of result.entries){
      if(entry.kind==='file' && (isReport(entry.path)||/\.(dart|rs|tsx?|jsx?|[cm]js|kt|swift|java|cs|py|go|vue)$/i.test(entry.path))
        && !/(^|\/)(test|tests|integration_test|generated|vendor|build|fixtures|node_modules|target)\/|[._](test|spec|g|min|generated)\.|frb_generated/i.test(entry.path))files.push(entry.path)
    }
    if(!result.next) break
    if(page===49) throw Error()
    after=result.next
  }
  files.sort((a,b)=>priority(a)-priority(b)||a.localeCompare(b))
  const sources:Source[]=[]
  let bytes=0
  let cursor=0
  let completed=0
  let unreadable=0
  const maxBytes=48*1024*1024
  const limit=Math.min(files.length,6000)
  async function worker(){
    while(cursor<limit && bytes<maxBytes){
      signal.throwIfAborted()
      const path=files[cursor++]
      const f=await inspectionFile(id, path, signal)
      if(f.state!=='text'||f.size>512*1024){
        if(!isReport(path))unreadable++
      }else if(bytes+f.size<=maxBytes){
        bytes+=f.size
        sources.push({path,text:f.text})
      }
      progress(++completed,limit)
    }
  }
  await Promise.all(Array.from({length:4},worker))
  const end=await inspectionPage(id, signal, undefined, 1)
  if(end.generation!==generation || end.state!=='ready')throw Error()
  const code=sources.filter(f=>!isReport(f.path))
  const byName=new Map(code.map(f=>[f.path,f.text]))
  const records=sources.filter(f=>isReport(f.path)).sort((a,b)=>a.path.localeCompare(b.path)).slice(0,32)
  const reports=await Promise.all(records.map(f=>verifyReport(f.path,f.text,byName).catch(()=>null)))
  const total=files.filter(path=>!isReport(path)).length
  const suggestions=code.filter(f=>/\.[cm]?js$/i.test(f.path)).map(f=>({file:f.path,family:recommend(f.text)}))
    .filter(s=>s.family&&!reports.some(r=>r?.file===s.file&&r.family===s.family)).slice(0,5)
  signal.throwIfAborted()
  return {count:code.length,total,unreadable,outside:total-code.length-unreadable,
    leads:inspectSources(code),reports,suggestions,skipped:files.length-total-records.length}
}

function priority(path:string){
  if(isReport(path))return 2
  return /calendar|hijri|invoice|commercial|erp|costing|currency|money|ledger|prayer|notification/i.test(path)?0:1
}
