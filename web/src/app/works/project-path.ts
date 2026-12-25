// One job: a path of the repository as the project's own folder names it.

/** One from elsewhere in the repository keeps its whole name. `prefix` is where the project's folder lies in it. */
export function projectPath(prefix: string, path: string): string {
  const from = prefix === '' || prefix.endsWith('/') ? prefix : `${prefix}/`
  return path.startsWith(from) ? path.slice(from.length) : path
}
