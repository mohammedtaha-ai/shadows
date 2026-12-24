// Asks the page itself, in its own world, which component drew an element: a React or Vue page in
// development says so. All of it is the page's word.
(selector => {
  const short = text => typeof text === 'string' ? text.slice(0, 200) : ''
  try {
    const element = document.querySelector(selector)
    if (!element) return null
    const names = []
    let source = ''
    const say = (name, file) => { if (name && names.at(-1) !== name && names.length < 4) names.push(short(name)); if (!source && file) source = short(file) }
    for (let at = element; at && names.length === 0; at = at.parentElement) {
      const key = Object.keys(at).find(name => name.startsWith('__reactFiber$') || name.startsWith('__reactInternalInstance$'))
      if (key) {
        for (let fiber = at[key]; fiber && names.length < 4; fiber = fiber.return) {
          // React 18 names the place in `_debugSource`. 19 keeps the stack of the JSX call, which
          // tells the file; its line is the served file's, not the source's, so it is left out.
          const calls = String(fiber._debugStack?.stack ?? '').split('\n').filter(line => !/node_modules|\.vite\/|jsx-(dev-)?runtime|react.stack.top.frame/.test(line)).join('\n')
          const file = /(?:https?|file):\/\/[^\s):]*(?::\d+)?(\/[^\s):?]+)/.exec(calls)?.[1]?.slice(1) ?? ''
          const place = fiber._debugSource ? `${fiber._debugSource.fileName}:${fiber._debugSource.lineNumber}` : file
          const type = fiber.type?.render ?? fiber.type?.type ?? fiber.type
          say(typeof type === 'function' ? type.displayName || type.name : '', place)
        }
      }
      const vue = at.__vueParentComponent
      for (let part = vue; part && names.length < 4; part = part.parent) say(part.type?.__name || part.type?.name, part.type?.__file)
      const old = at.__vue__?.$options
      if (old) say(old.name || old._componentTag, old.__file)
    }
    return names.length ? { names, source } : null
  } catch { return null }
})
