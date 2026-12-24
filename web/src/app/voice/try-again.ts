// One job: trying again, a few times and from memory alone, what a passing reason stopped.

/** Asks `attempt` until its answer stands. `wait` says how long to wait after an answer
 * before the next try, or `null` when that answer stands. One try at a time: the next
 * starts only after the one before has answered. Rejects once `signal` is aborted. */
export async function tryAgain<T>(
  attempt: () => T | Promise<T>,
  wait: (answer: T, tries: number) => number | null,
  signal: AbortSignal,
): Promise<T> {
  for (let tries = 1; ; tries += 1) {
    signal.throwIfAborted()
    const answer = await attempt()
    const ms = wait(answer, tries)
    if (ms === null) return answer
    await pause(ms, signal)
  }
}

function pause(ms: number, signal: AbortSignal): Promise<void> {
  return new Promise((resolve, reject) => {
    if (signal.aborted) return reject(signal.reason)
    const cancel = () => { clearTimeout(timer); reject(signal.reason) }
    const timer = setTimeout(() => { signal.removeEventListener('abort', cancel); resolve() }, ms)
    signal.addEventListener('abort', cancel, { once: true })
  })
}
