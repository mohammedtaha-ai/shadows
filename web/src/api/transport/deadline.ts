import { deadlines } from './deadlines.generated'
import { daemonOrigin } from '../daemon-origin'

const base = new URL(daemonOrigin()).pathname.replace(/\/$/, '')
const routes = deadlines.map(([method,path,ms]) => ({
  method, parts:path.split('/'), ms, parameters:path.split('{').length-1,
})).sort((a,b)=>a.parameters-b.parameters)

/** What almost every operation has: the daemon's own thirty seconds, and five to hear its answer. */
const COMMON_MS = 35_000

/** An operation the table does not name yet is a mistake of ours and no reason to refuse the person:
 * it gets the common deadline, and the console says which one it is. */
export function deadlineFor(method:string, pathname:string): number | null {
  const parts = (base && pathname.startsWith(base+'/') ? pathname.slice(base.length) : pathname).split('/')
  const match = routes.find(r => r.method===method && r.parts.length===parts.length &&
    r.parts.every((part,i)=>part===parts[i] || (part.startsWith('{') && !!parts[i])))
  if (!match) {
    console.error(`No deadline is written for ${method} ${pathname}. Run npm run gen:api.`)
    return COMMON_MS
  }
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
