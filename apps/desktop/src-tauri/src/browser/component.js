// Asks the page itself, in its own world, which component drew an element: a React or Vue page in
// development says so, and where it is written and used. All of it is the page's word; `source.rs`
// makes the source's line of a place.
(selector => {
  const short = text => typeof text === 'string' ? text.slice(0, 200) : ''
  try {
    const element = document.querySelector(selector)
    if (!element) return null
    const names = []
    const places = []
    const say = name => { if (name && names.at(-1) !== name && names.length < 4) names.push(short(name)) }
    const vueFile = file => { if (places.length === 0 && typeof file === 'string' && file) places.push({ text: file }) }
    for (let at = element; at && names.length === 0; at = at.parentElement) {
      const key = Object.keys(at).find(name => name.startsWith('__reactFiber$') || name.startsWith('__reactInternalInstance$'))
      if (key) {
        for (let fiber = at[key]; fiber && names.length < 4; fiber = fiber.return) {
          const type = fiber.type?.render ?? fiber.type?.type ?? fiber.type
          say(typeof type === 'function' ? type.displayName || type.name : '')
        }
        // The element's own fiber says where it is written; its owner, where the component that
        // wrote it is used. React 18 names the place, 19 keeps the stack of the JSX call.
        for (let fiber = places.length === 0 ? at[key] : null; fiber && places.length < 8; fiber = fiber._debugOwner) {
          const said = fiber._debugSource
          const stack = fiber._debugStack?.stack
          if (said) places.push({ text: `${said.fileName}:${said.lineNumber}${said.columnNumber ? `:${said.columnNumber}` : ''}` })
          else if (stack) places.push({ stack: String(stack).slice(0, 4000) })
        }
      }
      const vue = at.__vueParentComponent
      for (let part = vue; part && names.length < 4; part = part.parent) { say(part.type?.__name || part.type?.name); vueFile(part.type?.__file) }
      const old = at.__vue__?.$options
      if (old) { say(old.name || old._componentTag); vueFile(old.__file) }
    }
    return names.length ? { names, places } : null
  } catch { return null }
})
