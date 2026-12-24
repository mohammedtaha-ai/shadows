(() => {
  const memory = () => {
    const kept = new Map()
    return {
      getItem: key => kept.get(String(key)) ?? null,
      setItem: (key, value) => { kept.set(String(key), String(value)) },
      removeItem: key => { kept.delete(String(key)) },
      clear: () => kept.clear(),
      key: at => [...kept.keys()][at] ?? null,
      get length() { return kept.size },
    }
  }
  for (const name of ['localStorage', 'sessionStorage']) {
    try { void window[name].length } catch {
      Object.defineProperty(window, name, { value: memory(), configurable: true })
    }
  }
  const tell = message => window.top.postMessage({ shadowsMockup: message }, '*')
  const openScreen = screen => tell({ screen: String(screen) })
  window.shadows = { openScreen }
  addEventListener('click', event => {
    const at = event.target instanceof Element ? event.target.closest('[data-screen]') : null
    if (!at || event.defaultPrevented) return
    event.preventDefault()
    openScreen(at.getAttribute('data-screen'))
  })
  // The path is /mockup/<project>/<mockup>/<revision>/<page>.
  addEventListener('DOMContentLoaded', () =>
    tell({ page: decodeURIComponent(location.pathname.split('/').slice(5).join('/')), title: document.title }))
})()
