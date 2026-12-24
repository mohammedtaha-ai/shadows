import { deadlines } from './deadlines.generated'
import { daemonOrigin } from '../daemon-origin'

const base = new URL(daemonOrigin()).pathname.replace(/\/$/, '')
// Routes read here before the daemon's document lists them.
const pending: [string,string,number|null][] = [['GET','/api/projects/{id}/galaxy',35000]]
const routes = [...deadlines, ...pending].map(([method,path,ms]) => ({
  method, parts:path.split('/'), ms, parameters:path.split('{').length-1,
})).sort((a,b)=>a.parameters-b.parameters)

export function deadlineFor(method:string, pathname:string): number | null {
  const parts = (base && pathname.startsWith(base+'/') ? pathname.slice(base.length) : pathname).split('/')
  const match = routes.find(r => r.method===method && r.parts.length===parts.length &&
    r.parts.every((part,i)=>part===parts[i] || (part.startsWith('{') && !!parts[i])))
  if (!match) throw new Error('No deadline policy for this API operation')
  return match.ms
}

export function retryAfter(value:string|null):number|undefined {
  if(!value) return
  if(/^\d+$/.test(value)) {
    const ms=Number(value)*1000
    return Number.isSafeInteger(ms) ? ms : undefined
  }
  if(!/^[A-Za-z]{3}, /.test(value)) return
  const time=Date.parse(value)
  return Number.isFinite(time) ? Math.max(0,time-Date.now()) : undefined
}
