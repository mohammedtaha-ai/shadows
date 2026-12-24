// The layer the person marks a page in. It runs in a world of its own: the page can neither read it
// nor call it, and only a real press of a key or the mouse changes a mark, so a comment here is
// always the person's. What it reads of the page (names, words, sizes) is the page's word for it.
(() => {
  // A layer of this kind can be here already when its world was lost; it has nothing to say any more.
  for (const old of document.querySelectorAll('[data-shadows-marks]')) old.remove()
  const MOST = 40, SVG = 'http://www.w3.org/2000/svg'
  const doc = Math.random().toString(36).slice(2)
  let on = false, mode = 'element', next = 1, version = 0, sends = 0, toggles = 0, place = here()
  let marks = [], editing = null, hovered = null, drag = null, gap = null, posing = false
  let host = null, layer, plane, drawing, frame = 0

  function here() { return location.origin + location.pathname + location.search }
  const changed = () => { version++ }
  const make = (tag, className, ...children) => {
    const made = document.createElement(tag)
    if (className) made.className = className
    made.append(...children)
    return made
  }
  const vector = (tag, attributes, ...children) => {
    const made = document.createElementNS(SVG, tag)
    for (const [name, value] of Object.entries(attributes)) made.setAttribute(name, value)
    made.append(...children)
    return made
  }
  const icon = (...paths) => vector('svg', { viewBox: '0 0 24 24', width: 16, height: 16, fill: 'none', stroke: 'currentColor', 'stroke-width': 2, 'stroke-linecap': 'round', 'stroke-linejoin': 'round', 'aria-hidden': 'true' }, ...paths.map(d => vector('path', { d })))
  const ICONS = {
    element: ['M12.6 12.6 19 19', 'M3.7 3.04a.5.5 0 0 0-.65.65l6.5 16a.5.5 0 0 0 .95-.06l1.57-6.08a2 2 0 0 1 1.45-1.44l6.1-1.57a.5.5 0 0 0 .07-.95z'],
    pencil: ['M21.17 6.81a1 1 0 0 0-3.98-3.98L3.84 16.17a2 2 0 0 0-.5.83l-1.32 4.35a.5.5 0 0 0 .62.62l4.35-1.32a2 2 0 0 0 .83-.5z', 'm15 5 4 4'],
    rectangle: ['M5 3h14a2 2 0 0 1 2 2v14a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2V5a2 2 0 0 1 2-2z'],
    text: ['M4 7V4h16v3', 'M9 20h6', 'M12 4v16'],
    clear: ['M3 6h18', 'M19 6v14a2 2 0 0 1-2 2H7a2 2 0 0 1-2-2V6', 'M8 6V4a2 2 0 0 1 2-2h4a2 2 0 0 1 2 2v2', 'M10 11v6', 'M14 11v6'],
    close: ['M18 6 6 18', 'm6 6 12 12'], save: ['M20 6 9 17l-5-5'],
  }
  const STYLE = `
    :host{all:initial!important;position:fixed!important;inset:0!important;pointer-events:none!important;z-index:2147483647!important;display:block!important}
    *{box-sizing:border-box;font-family:system-ui,"Segoe UI",sans-serif}
    .plane{position:fixed;inset:0;cursor:crosshair}
    .on .plane{pointer-events:auto}
    svg.ink{position:fixed;inset:0;width:100%;height:100%;overflow:visible}
    .box{position:fixed;border:2px solid var(--line);background:color-mix(in srgb,var(--line) 14%,transparent);border-radius:4px}
    .rectangle{background:none}.text{border:0;background:none}
    .hover{border-width:1.5px;border-style:dashed}
    .name{position:fixed;font-size:11px;line-height:18px;padding:0 7px;border-radius:5px;background:var(--line);color:var(--on-line);max-width:60vw;overflow:hidden;text-overflow:ellipsis;white-space:nowrap}
    .badge{position:fixed;min-width:24px;height:24px;padding:0 6px;display:grid;place-items:center;border:0;border-radius:12px 12px 2px 12px;background:var(--line);color:var(--on-line);font-size:12px;font-weight:650;line-height:1;box-shadow:0 2px 8px rgb(0 0 0/.25)}
    .on .badge{pointer-events:auto;cursor:pointer}.badge:hover{filter:brightness(1.12)}
    .words{position:fixed;color:var(--line);font-size:16px;font-weight:600;line-height:1.35;white-space:pre-wrap;max-width:320px;text-shadow:0 0 3px var(--card),0 0 3px var(--card)}
    .panel{position:fixed;pointer-events:auto;display:flex;align-items:center;gap:2px;padding:4px;background:var(--card);color:var(--text);border:1px solid var(--border);border-radius:14px;box-shadow:0 10px 32px rgb(0 0 0/.28)}
    .bar{left:50%;bottom:16px;transform:translateX(-50%);max-width:calc(100vw - 16px)}
    button{font:inherit}
    .panel button{display:grid;place-items:center;height:30px;min-width:30px;padding:0 6px;border:0;border-radius:9px;background:none;color:var(--soft);cursor:pointer;font-size:13px;font-weight:550}
    .panel button:hover{background:var(--tint);color:var(--text)}
    .panel button:focus-visible{outline:2px solid var(--line)}
    .panel button[aria-pressed=true]{background:var(--tint);color:var(--line)}
    .panel button:disabled{opacity:.4;pointer-events:none}
    .panel .go{background:var(--line);color:var(--on-line);padding:0 12px}.panel .go:hover{background:var(--line);color:var(--on-line);filter:brightness(1.1)}
    .bar i{width:1px;height:18px;margin:0 4px;background:var(--border)}
    .comment{width:min(300px,calc(100vw - 16px));align-items:end}
    textarea{flex:1;min-width:0;height:30px;max-height:120px;padding:6px 8px;border:0;outline:0;resize:none;background:none;color:var(--text);font-size:13px;line-height:18px;text-align:start;unicode-bidi:plaintext}
    textarea::placeholder{color:var(--soft)}
    .cover{position:fixed}.mask{position:fixed;background:repeating-linear-gradient(90deg,#8d8a99 0 6px,#a19eac 6px 12px);border-radius:4px}
    .through *{pointer-events:none!important}[hidden]{display:none!important}`

  const only = selector => { try { return document.querySelectorAll(selector).length === 1 } catch { return false } }
  const selectorOf = element => {
    const parts = []
    for (let at = element; at && at.nodeType === 1; at = at.parentElement) {
      const name = CSS.escape(at.localName), test = at.getAttribute('data-testid')
      const own = at.id ? '#' + CSS.escape(at.id) : test ? `[data-testid="${CSS.escape(test)}"]` : null
      if (own && only(own)) { parts.unshift(own); break }
      const same = at.parentElement ? [...at.parentElement.children].filter(other => other.localName === at.localName) : []
      parts.unshift(same.length > 1 ? `${name}:nth-of-type(${same.indexOf(at) + 1})` : name)
      if (only(parts.join(' > '))) break
    }
    return parts.join(' > ').slice(0, 600)
  }
  const find = selector => { try { return document.querySelector(selector) } catch { return null } }
  const short = (text, length) => (text ?? '').replace(/\s+/g, ' ').trim().slice(0, length)
  // What a person typed is theirs: a field's value is never read, nor the words of an editable part.
  const TYPED = 'input,textarea,select,[contenteditable]:not([contenteditable=false])'
  const wordsOf = element => {
    if (element.closest(TYPED)) return ''
    const walk = document.createTreeWalker(element, NodeFilter.SHOW_TEXT | NodeFilter.SHOW_ELEMENT, node => {
      if (node.nodeType === 3) return NodeFilter.FILTER_ACCEPT
      return node.matches(TYPED + ',script,style,noscript,template,[hidden]') || getComputedStyle(node).display === 'none'
        ? NodeFilter.FILTER_REJECT : NodeFilter.FILTER_SKIP
    })
    let words = ''
    while (words.length < 900 && walk.nextNode()) words += ' ' + walk.currentNode.data
    return short(words, 400)
  }
  const nameOf = element => {
    const labelled = element.getAttribute('aria-labelledby')?.split(/\s+/).map(id => document.getElementById(id)?.textContent).join(' ')
    return short(element.getAttribute('aria-label') || labelled || element.labels?.[0]?.textContent || element.getAttribute('alt') || element.getAttribute('placeholder') || element.getAttribute('title'), 120)
  }

  // The deepest element of the page at a point, inside open shadow roots too.
  const under = (x, y) => {
    layer.classList.add('through')
    let element = document.elementFromPoint(x, y)
    while (element?.shadowRoot) {
      const inner = element.shadowRoot.elementFromPoint(x, y)
      if (!inner || inner === element) break
      element = inner
    }
    layer.classList.remove('through')
    return element
  }
  // A drawing belongs to the smallest element around all of it, and moves with that element.
  const around = area => {
    let element = under(area.x + area.width / 2, area.y + area.height / 2) ?? document.body
    while (element.parentElement) {
      const box = element.getBoundingClientRect()
      if (box.left <= area.x && box.top <= area.y && box.right >= area.x + area.width && box.bottom >= area.y + area.height) break
      element = element.parentElement
    }
    return element
  }
  const elementOf = mark => {
    if (!mark.element?.isConnected) mark.element = find(mark.selector)
    return mark.element
  }
  const areaOf = mark => {
    const box = elementOf(mark)?.getBoundingClientRect()
    if (!box || (mark.kind === 'element' && box.width === 0 && box.height === 0)) return null
    return mark.kind === 'element' ? { x: box.left, y: box.top, width: box.width, height: box.height }
      : { x: box.left + mark.dx, y: box.top + mark.dy, width: mark.width, height: mark.height }
  }

  const add = (kind, element, area, points) => {
    if (marks.length >= MOST) return
    const box = element.getBoundingClientRect()
    const mark = {
      id: next, kind, comment: '', element, selector: selectorOf(element), tag: element.localName,
      role: short(element.getAttribute('role') || (element.localName === 'input' ? element.type : ''), 40),
      name: nameOf(element), words: wordsOf(element),
      dx: area.x - box.left, dy: area.y - box.top, width: area.width, height: area.height, points, saved: false,
    }
    next++
    marks.push(mark)
    draw(mark)
    edit(mark)
  }
  const drop = mark => {
    if (editing === mark) closeEditor()
    for (const part of mark.parts ?? []) part.remove()
    marks = marks.filter(other => other !== mark)
    if (mark.saved) changed()
  }
  const draw = mark => {
    const badge = make('button', 'badge', String(mark.id))
    badge.type = 'button'
    badge.setAttribute('aria-label', `Mark ${mark.id}`)
    badge.addEventListener('click', event => { if (event.isTrusted) { settle(); edit(mark) } })
    let shape
    if (mark.kind === 'pencil') {
      shape = vector('polyline', { fill: 'none', stroke: 'var(--line)', 'stroke-width': 3, 'stroke-linecap': 'round', 'stroke-linejoin': 'round', points: mark.points.map(point => point.join(',')).join(' ') })
      drawing.append(shape)
    } else {
      shape = make('div', mark.kind === 'text' ? 'words' : `box ${mark.kind}`)
      shape.dir = 'auto'
      plane.after(shape)
    }
    layer.insertBefore(badge, hover)
    mark.parts = [shape, badge]
    follow(mark)
  }
  const follow = mark => {
    const [shape, badge] = mark.parts
    const area = areaOf(mark)
    shape.style.display = badge.style.display = area ? '' : 'none'
    if (!area) return
    if (mark.kind === 'pencil') shape.setAttribute('transform', `translate(${area.x} ${area.y})`)
    else {
      Object.assign(shape.style, { left: area.x + 'px', top: area.y + 'px' })
      if (mark.kind === 'text') shape.textContent = mark.comment
      else Object.assign(shape.style, { width: area.width + 'px', height: area.height + 'px' })
    }
    // Above the corner, or inside it where the page begins.
    Object.assign(badge.style, { left: Math.max(2, area.x - 12) + 'px', top: (area.y >= 26 ? area.y - 24 : Math.max(2, area.y + 2)) + 'px' })
    if (editing === mark) placeEditor(area)
  }

  let comment, field, bar, hover, hoverName, line, lineName, sendButton, clearButton
  const placeEditor = area => {
    const { offsetWidth: width, offsetHeight: height } = comment
    const below = area.y + area.height + 8
    const top = below + height < innerHeight - 60 ? below : area.y - height - 34 > 8 ? area.y - height - 34 : Math.min(area.y + 34, innerHeight - height - 64)
    comment.style.left = Math.max(8, Math.min(area.x, innerWidth - width - 8)) + 'px'
    comment.style.top = Math.max(8, top) + 'px'
  }
  const edit = mark => {
    if (!on) return
    editing = mark
    field.value = mark.comment
    field.placeholder = mark.kind === 'text' ? 'Write on the page' : 'Add a comment'
    comment.hidden = false
    grow()
    const area = areaOf(mark)
    if (area) placeEditor(area)
    field.focus({ preventScroll: true })
  }
  const grow = () => { field.style.height = '30px'; field.style.height = Math.min(120, field.scrollHeight) + 'px' }
  const closeEditor = () => { editing = null; comment.hidden = true }
  const settle = () => {
    const mark = editing
    if (!mark) return
    const said = field.value.trim().slice(0, 1000)
    closeEditor()
    if (mark.kind === 'text' && said === '') return drop(mark)
    if (mark.saved && mark.comment === said) return
    mark.comment = said
    mark.saved = true
    follow(mark)
    changed()
  }
  const abandon = () => {
    const mark = editing
    closeEditor()
    if (mark && !mark.saved) drop(mark)
  }

  const press = event => {
    if (!event.isTrusted || event.button !== 0) return
    event.preventDefault()
    if (editing) settle()
    gap = null
    drag = { x: event.clientX, y: event.clientY, points: [[event.clientX, event.clientY]], moved: false }
    plane.setPointerCapture(event.pointerId)
  }
  const move = event => {
    const at = { x: event.clientX, y: event.clientY }
    if (!drag) { hovered = mode === 'element' ? under(at.x, at.y) : null; return }
    drag.moved ||= Math.hypot(at.x - drag.x, at.y - drag.y) > 5
    drag.to = at
    if (mode === 'pencil' && drag.points.length < 600) drag.points.push([at.x, at.y])
    if (mode === 'element' && drag.moved) { hovered = null; gap = measure(drag, at) }
  }
  // Nearly level or upright is meant to be: the gap is one number then.
  const measure = (from, to) => {
    const width = Math.abs(to.x - from.x), height = Math.abs(to.y - from.y)
    const level = height * 6 < width, upright = width * 6 < height
    return { x1: from.x, y1: from.y, x2: upright ? from.x : to.x, y2: level ? from.y : to.y,
      said: level ? `${Math.round(width)} px` : upright ? `${Math.round(height)} px` : `${Math.round(width)} × ${Math.round(height)} px` }
  }
  const release = event => {
    if (!drag) return
    const { x, y, to = { x, y }, points, moved } = drag
    drag = null
    if (!event.isTrusted) return
    if (mode === 'element') {
      if (moved) return
      const element = under(x, y)
      if (!element || element === document.documentElement) return
      const known = marks.find(mark => mark.kind === 'element' && elementOf(mark) === element)
      const box = element.getBoundingClientRect()
      return known ? edit(known) : add('element', element, { x: box.left, y: box.top, width: box.width, height: box.height })
    }
    if (mode === 'text') {
      const area = { x, y: y - 11, width: 1, height: 22 }
      return add('text', around(area), area)
    }
    if (!moved) return
    const xs = mode === 'pencil' ? points.map(point => point[0]) : [x, to.x], ys = mode === 'pencil' ? points.map(point => point[1]) : [y, to.y]
    const area = { x: Math.min(...xs), y: Math.min(...ys), width: Math.max(...xs) - Math.min(...xs), height: Math.max(...ys) - Math.min(...ys) }
    add(mode, around(area), area, mode === 'pencil' ? points.map(point => [Math.round(point[0] - area.x), Math.round(point[1] - area.y)]) : undefined)
  }
  // The layer lies over the page, so the page's own scrolling is done for it.
  const wheel = event => {
    if (event.ctrlKey) return
    event.preventDefault()
    const unit = event.deltaMode === 1 ? 16 : event.deltaMode === 2 ? innerHeight : 1
    const x = event.deltaX * unit, y = event.deltaY * unit
    for (let element = under(event.clientX, event.clientY); element; element = element.parentElement) {
      const { overflowX, overflowY } = getComputedStyle(element)
      const before = element.scrollTop + element.scrollLeft
      if (/auto|scroll/.test(overflowX + overflowY)) element.scrollBy(x, y)
      if (element.scrollTop + element.scrollLeft !== before) return
    }
    scrollBy(x, y)
  }

  const setMode = to => { settle(); mode = to; hovered = gap = null; show() }
  const show = () => {
    for (const button of bar.querySelectorAll('[data-mode]')) button.setAttribute('aria-pressed', String(button.dataset.mode === mode))
    layer.classList.toggle('on', on)
    bar.hidden = !on || posing
    comment.hidden = editing === null || posing
  }
  const button = (label, shape, act) => {
    const made = make('button', '', typeof shape === 'string' ? shape : icon(...shape))
    made.type = 'button'
    made.title = label
    made.setAttribute('aria-label', label)
    made.addEventListener('click', event => { if (event.isTrusted) act() })
    return made
  }
  const build = theme => {
    host = document.createElement('div')
    host.setAttribute('data-shadows-marks', '')
    const root = host.attachShadow({ mode: 'closed' })
    const sheet = new CSSStyleSheet()
    sheet.replaceSync(STYLE)
    root.adoptedStyleSheets = [sheet]
    plane = make('div', 'plane')
    drawing = vector('svg', { class: 'ink' })
    line = vector('path', { fill: 'none', stroke: 'var(--line)', 'stroke-width': 2, 'marker-start': 'none' })
    drawing.append(line)
    hover = make('div', 'box hover'); hoverName = make('div', 'name'); lineName = make('div', 'name')
    comment = make('div', 'panel comment'); field = make('textarea', '')
    field.dir = 'auto'; field.rows = 1; field.maxLength = 1000
    field.setAttribute('aria-label', 'Comment')
    comment.append(field, button('Delete this mark', ICONS.clear, () => { const mark = editing; closeEditor(); if (mark) drop(mark) }), button('Save', ICONS.save, settle))
    bar = make('div', 'panel bar')
    bar.setAttribute('role', 'toolbar'); bar.setAttribute('aria-label', 'Mark this page')
    for (const [kind, label] of [['element', 'Select an element'], ['pencil', 'Pencil'], ['rectangle', 'Rectangle'], ['text', 'Text']]) {
      const tool = button(label, ICONS[kind], () => setMode(kind))
      tool.dataset.mode = kind
      bar.append(tool)
    }
    clearButton = button('Clear all', ICONS.clear, clear)
    sendButton = button('Send', 'Send', () => { settle(); if (marks.length > 0) { sends++; changed() } })
    sendButton.className = 'go'
    bar.append(make('i'), clearButton, sendButton, button('Close', ICONS.close, () => leave()))
    layer = make('div', '')
    layer.append(plane, drawing, hover, hoverName, lineName, comment, bar)
    root.append(layer)
    dress(theme)
    plane.addEventListener('pointerdown', press)
    plane.addEventListener('pointermove', move)
    plane.addEventListener('pointerup', release)
    plane.addEventListener('pointerleave', () => { if (!drag) hovered = null })
    plane.addEventListener('wheel', wheel, { passive: false })
    field.addEventListener('input', grow)
    field.addEventListener('keydown', event => {
      if (!event.isTrusted || event.isComposing) return
      if (event.key === 'Enter' && !event.shiftKey) { event.preventDefault(); settle() }
      else if (event.key === 'Escape') { event.preventDefault(); abandon() }
    })
    // What is typed here is not the page's to act on.
    for (const name of ['keydown', 'keyup', 'keypress', 'input', 'beforeinput', 'paste', 'click', 'mousedown', 'mouseup', 'pointerdown', 'pointerup', 'focusin', 'focusout'])
      host.addEventListener(name, event => event.stopPropagation())
  }
  const dress = theme => {
    for (const [name, value] of Object.entries(theme ?? {})) host.style.setProperty('--' + name, value)
  }
  const attach = () => {
    // A modal dialog makes everything outside it inert, so the layer goes inside.
    const parent = [...document.querySelectorAll('dialog:modal')].at(-1) ?? document.documentElement
    if (host.parentNode !== parent) parent.append(host)
  }
  const tick = () => {
    frame = 0
    if (!on && marks.length === 0) { host?.remove(); return }
    if (here() !== place) return left()
    attach()
    for (const mark of marks) follow(mark)
    const known = marks.some(mark => mark.kind === 'element' && mark.element === hovered)
    const box = on && !posing && !drag && !editing && !known && hovered?.isConnected ? hovered.getBoundingClientRect() : null
    hover.hidden = hoverName.hidden = !box
    if (box) {
      Object.assign(hover.style, { left: box.left + 'px', top: box.top + 'px', width: box.width + 'px', height: box.height + 'px' })
      hoverName.textContent = `${hovered.localName}  ${Math.round(box.width)} × ${Math.round(box.height)}`
      Object.assign(hoverName.style, { left: Math.max(2, box.left) + 'px', top: (box.top > 22 ? box.top - 20 : box.bottom + 3) + 'px' })
    }
    const sketch = drag?.moved && drag.to && (mode === 'rectangle' || mode === 'pencil')
    line.setAttribute('d', gap ? `M${gap.x1} ${gap.y1}L${gap.x2} ${gap.y2}` + ends(gap)
      : !sketch ? '' : mode === 'pencil' ? 'M' + drag.points.map(point => point.join(' ')).join('L')
      : `M${drag.x} ${drag.y}H${drag.to.x}V${drag.to.y}H${drag.x}Z`)
    lineName.hidden = !gap
    if (gap) {
      lineName.textContent = gap.said
      Object.assign(lineName.style, { left: (gap.x1 + gap.x2) / 2 + 8 + 'px', top: (gap.y1 + gap.y2) / 2 + 6 + 'px' })
    }
    clearButton.disabled = sendButton.disabled = marks.length === 0
    frame = requestAnimationFrame(tick)
  }
  const ends = ({ x1, y1, x2, y2 }) => {
    const length = Math.hypot(x2 - x1, y2 - y1) || 1, x = (y2 - y1) / length * 5, y = -(x2 - x1) / length * 5
    return `M${x1 - x} ${y1 - y}L${x1 + x} ${y1 + y}M${x2 - x} ${y2 - y}L${x2 + x} ${y2 + y}`
  }
  // Another page of the same document: what was drawn belonged to the one before.
  const left = () => { place = here(); clear(); leave() }
  const clear = () => {
    for (const mark of [...marks]) { mark.saved = false; drop(mark) }
    gap = null
    changed()
  }
  const leave = () => {
    if (!on) return
    settle()
    on = false
    hovered = gap = drag = null
    show()
    changed()
  }
  const start = (theme, first) => {
    if (!host) build(theme)
    dress(theme)
    if (marks.length === 0) { place = here(); next = first }
    on = true
    show()
    changed()
    if (!frame) tick()
    window.focus()
  }

  window.addEventListener('keydown', event => {
    if (!event.isTrusted) return
    if (event.ctrlKey && event.shiftKey && event.code === 'KeyS') { event.preventDefault(); event.stopImmediatePropagation(); toggles++; changed() }
    else if (event.key === 'Escape' && on && !editing) { event.preventDefault(); event.stopImmediatePropagation(); leave() }
  }, true)

  // What lies behind an element, as one colour nothing shows through.
  const solidOf = element => {
    for (let at = element; at; at = at.parentElement) {
      const colour = getComputedStyle(at).backgroundColor
      if (/^rgb\(/.test(colour)) return colour
    }
    return '#fff'
  }
  // The fields on screen that hold something are covered while the picture is taken.
  let masks = []
  const pose = (still, bare) => {
    posing = still && bare
    for (const mask of masks) mask.remove()
    masks = []
    if (!host) return
    show()
    if (still) for (const element of document.querySelectorAll('input,textarea,[contenteditable]:not([contenteditable=false])')) {
      const plain = /^(button|submit|reset|checkbox|radio|range|color|image|hidden)$/
      if (element.localName === 'input' && plain.test(element.type)) continue
      if (!(element.value ?? element.textContent)) continue
      const box = element.getBoundingClientRect()
      if (box.width === 0 || box.bottom < 0 || box.top > innerHeight) continue
      const mask = make('div', 'mask')
      Object.assign(mask.style, { left: box.left + 8 + 'px', top: box.top + box.height / 2 - 5 + 'px', width: Math.max(10, Math.min(box.width - 16, 90)) + 'px', height: '10px' })
      const cover = make('div', 'cover')
      Object.assign(cover.style, { left: box.left + 'px', top: box.top + 'px', width: box.width + 'px', height: box.height + 'px', backgroundColor: solidOf(element), borderRadius: getComputedStyle(element).borderRadius, border: `1px solid ${getComputedStyle(element).borderColor}` })
      plane.before(cover, mask)
      masks.push(cover, mask)
    }
  }

  window.__shadowsMarks = {
    read: () => JSON.stringify({
      doc, place, title: document.title, on, version, sends, toggles,
      marks: marks.filter(mark => mark.saved).map(({ element: _, parts: __, saved: ___, ...mark }) => {
        const area = areaOf(marks.find(other => other.id === mark.id))
        return { ...mark, found: area !== null, area,
          seen: area !== null && area.x + area.width > 0 && area.y + area.height > 0 && area.x < innerWidth && area.y < innerHeight }
      }),
    }),
    start, leave, clear, pose,
    remove(id) { const mark = marks.find(other => other.id === id); if (mark) drop(mark) },
    edit(id) {
      const mark = marks.find(other => other.id === id)
      if (!mark) return
      elementOf(mark)?.scrollIntoView({ block: 'center' })
      settle()
      edit(mark)
    },
    // The same page loaded again: each mark whose element is still there comes back.
    restore(theme, first, was, before) {
      place = here()
      if (!host) build(theme)
      dress(theme)
      next = first
      for (const mark of before) {
        const back = { ...mark, saved: true, element: null }
        marks.push(back)
        draw(back)
      }
      // The page draws itself after it loads: a mark waits for its element a while.
      setTimeout(() => { for (const mark of [...marks]) if (!elementOf(mark)) drop(mark) }, 5000)
      on = was
      show()
      changed()
      if (!frame) tick()
    },
  }
})()
