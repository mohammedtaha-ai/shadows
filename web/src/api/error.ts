import { ApiError } from './transport'
export { ApiError }

export function uncertain(error:unknown):boolean {
  return error instanceof ApiError && (error.problem.kind==='unreachable'||error.problem.kind==='timeout'||
    (error.problem.status!==undefined && [502,504].includes(error.problem.status)))
}

/** The code Core refused with, when the daemon answered one. */
export function daemonCode(error: unknown): string | null {
  return error instanceof ApiError && error.problem.kind === 'daemon' ? error.problem.code : null
}

export function retryLost(failures: number, error: Error): boolean {
  if (failures !== 0 || !(error instanceof ApiError) || error.method !== 'GET') return false
  const p = error.problem
  if (p.kind === 'unreachable' || p.kind === 'timeout') return true
  if (p.status === 429) return error.retryAfterMs != null && error.retryAfterMs <= 30_000
  return [502, 503, 504].includes(p.status)
}
export function retryDelayMs(_attempt: number, error: Error): number {
  return Math.max(2000, error instanceof ApiError ? error.retryAfterMs ?? 0 : 0)
}
export const requestDefaults = {
  queries: {retry: retryLost, retryDelay: retryDelayMs},
  mutations: {retry: false},
} as const
