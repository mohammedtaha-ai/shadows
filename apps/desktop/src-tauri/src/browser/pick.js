// Runs in the page only while the person is choosing an element. The page gets nothing from it:
// the choice waits here as plain text until the desktop reads it.
(() => {
  window.__shadowsPick?.stop()
  const host = document.createElement('div')
  host.style.cssText = 'all:initial;position:fixed;inset:0;pointer-events:none;z-index:2147483647'
  const root = host.attachShadow({ mode: 'closed' })
  const part = css => { const made = document.createElement('div'); made.style.cssText = css; root.append(made); return made }
  const box = part('position:fixed;border:2px solid #7F77DD;background:rgba(127,119,221,.14);border-radius:4px;box-sizing:border-box;display:none')
  const tag = part('position:fixed;font:500 11px/1.6 system-ui,sans-serif;background:#534AB7;color:#fff;padding:1px 7px;border-radius:5px;display:none;max-width:60vw;overflow:hidden;text-overflow:ellipsis;white-space:nowrap')
  document.documentElement.append(host)
  const only = selector => { try { return document.querySelectorAll(selector).length === 1 } catch { return false } }
  const selectorOf = element => {
    const parts = []
    for (let at = element; at && at.nodeType === 1; at = at.parentElement) {
      const name = at.localName
      const test = at.getAttribute('data-testid')
      const short = at.id ? '#' + CSS.escape(at.id) : test ? `[data-testid="${CSS.escape(test)}"]` : null
      if (short && only(short)) { parts.unshift(short); break }
      const same = at.parentElement ? [...at.parentElement.children].filter(other => other.localName === name) : []
      parts.unshift(same.length > 1 ? `${name}:nth-of-type(${same.indexOf(at) + 1})` : name)
      if (only(parts.join(' > '))) break
    }
    return parts.join(' > ')
  }
  const short = (text, length) => (text ?? '').replace(/\s+/g, ' ').trim().slice(0, length)
  const show = element => {
    const area = element.getBoundingClientRect()
    Object.assign(box.style, { display: 'block', left: area.left + 'px', top: area.top + 'px', width: area.width + 'px', height: area.height + 'px' })
    tag.textContent = `${element.localName}  ${Math.round(area.width)} × ${Math.round(area.height)}`
    Object.assign(tag.style, { display: 'block', left: Math.max(0, area.left) + 'px', top: (area.top > 24 ? area.top - 22 : area.bottom + 4) + 'px' })
  }
  let picked = null, cancelled = false
  const under = event => event.composedPath().find(item => item instanceof Element) ?? null
  const swallow = event => { event.preventDefault(); event.stopImmediatePropagation() }
  const move = event => { const element = under(event); if (element && !picked) show(element) }
  const choose = event => {
    swallow(event)
    const element = under(event)
    if (!element || picked) return
    show(element)
    picked = {
      selector: selectorOf(element).slice(0, 600),
      tag: element.localName,
      role: short(element.getAttribute('role'), 60),
      label: short(element.getAttribute('aria-label') ?? element.getAttribute('alt') ?? element.getAttribute('placeholder'), 200),
      text: short(element.innerText, 600),
      width: Math.round(element.getBoundingClientRect().width),
      height: Math.round(element.getBoundingClientRect().height),
    }
  }
  const key = event => { if (event.key === 'Escape') { swallow(event); cancelled = true } }
  const listeners = [['mousemove', move], ['click', choose], ['keydown', key], ['pointerdown', swallow], ['pointerup', swallow], ['mousedown', swallow], ['mouseup', swallow]]
  for (const [name, listener] of listeners) window.addEventListener(name, listener, true)
  document.documentElement.style.setProperty('cursor', 'crosshair', 'important')
  window.__shadowsPick = {
    read: () => ({ picked, cancelled }),
    stop() {
      for (const [name, listener] of listeners) window.removeEventListener(name, listener, true)
      document.documentElement.style.removeProperty('cursor')
      host.remove()
      delete window.__shadowsPick
    },
  }
})()
