// One job: one terminal on the screen: its socket, its size and what is typed in it.
import { FitAddon } from '@xterm/addon-fit'
import { WebglAddon } from '@xterm/addon-webgl'
import { Terminal, type ITheme } from '@xterm/xterm'
import '@xterm/xterm/css/xterm.css'
import { useEffect, useRef, useState } from 'react'
import { terminalSocketUrl } from '@/api/terminals'
import { useMessages } from '@/i18n'
import { terminalMessages } from './messages'

const DARK: ITheme = { background: '#15131c', foreground: '#e6e3ee', cursor: '#b79cff', selectionBackground: '#5b4a8a88' }

/** What a page's theme variables come to, as xterm reads colours: it takes no `var()`. */
function themeOf(node: HTMLElement): ITheme {
  if (document.documentElement.classList.contains('dark')) return DARK
  const { color } = getComputedStyle(node)
  return { background: '#ffffff', foreground: color.startsWith('rgb') ? color : '#1f1b2e', cursor: '#6d28d9', selectionBackground: '#c4b5fd88',
    // The bright defaults are made for a dark screen and vanish on a light one.
    white: '#4b5563', brightWhite: '#1f2937', yellow: '#a16207', brightYellow: '#854d0e', green: '#15803d', brightGreen: '#166534',
    cyan: '#0e7490', brightCyan: '#155e75' }
}

type Standing = 'joining' | 'open' | 'lost' | 'ended'

export function TerminalScreen({ projectId, terminal, label, onEnded }: {
  projectId: string; terminal: string; label: string; onEnded: () => void
}) {
  const t = useMessages(terminalMessages)
  const box = useRef<HTMLDivElement>(null)
  const ended = useRef(onEnded)
  useEffect(() => { ended.current = onEnded })
  const [standing, setStanding] = useState<Standing>('joining')

  useEffect(() => {
    const node = box.current
    if (node === null) return
    const still = window.matchMedia?.('(prefers-reduced-motion: reduce)').matches === true
    const screen = new Terminal({
      fontFamily: '"JetBrains Mono", ui-monospace, monospace', fontSize: 12.5, cursorBlink: !still, scrollback: 10_000,
      theme: themeOf(node), allowProposedApi: false,
    })
    const fit = new FitAddon()
    screen.loadAddon(fit)
    screen.open(node)
    screen.textarea?.setAttribute('aria-label', label)
    try {
      const webgl = new WebglAddon()
      // The browser may take the context back; the plain renderer then goes on.
      webgl.onContextLoss(() => webgl.dispose())
      screen.loadAddon(webgl)
    } catch { /* No WebGL: the plain renderer draws it. */ }

    let socket: WebSocket | undefined
    let retry: ReturnType<typeof setTimeout> | undefined
    let failures = 0
    let over = false
    const send = (data: string | Uint8Array<ArrayBuffer>) => { if (socket?.readyState === WebSocket.OPEN) socket.send(data) }
    const size = () => {
      // A hidden panel has no size, and fitting to nothing would fold every line.
      if (node.clientWidth < 40 || node.clientHeight < 20) return
      fit.fit()
      send(JSON.stringify({ type: 'resize', cols: screen.cols, rows: screen.rows }))
    }
    const join = () => {
      const active = socket = new WebSocket(terminalSocketUrl(projectId, terminal))
      active.binaryType = 'arraybuffer'
      active.onopen = () => {
        failures = 0
        // Core sends the last output again to whoever joins.
        screen.reset()
        setStanding('open')
        size()
      }
      active.onmessage = ({ data }: MessageEvent<ArrayBuffer | string>) => {
        if (typeof data !== 'string') { screen.write(new Uint8Array(data)); return }
        over = true
        setStanding('ended')
        ended.current()
      }
      active.onclose = () => {
        if (over || active !== socket) return
        setStanding('lost')
        failures += 1
        if (failures <= 6) retry = setTimeout(join, Math.min(8_000, 400 * 2 ** (failures - 1)))
        // Refused each time: this terminal is gone, and the list says so.
        else ended.current()
      }
    }
    const typed = screen.onData(text => send(new TextEncoder().encode(text)))
    const pasted = screen.onBinary(text => send(Uint8Array.from(text, c => c.charCodeAt(0))))
    const watch = new ResizeObserver(size)
    watch.observe(node)
    const theme = new MutationObserver(() => { screen.options.theme = themeOf(node) })
    theme.observe(document.documentElement, { attributes: true, attributeFilter: ['class'] })
    join()
    screen.focus()
    return () => {
      over = true
      clearTimeout(retry)
      theme.disconnect()
      watch.disconnect()
      typed.dispose()
      pasted.dispose()
      socket?.close()
      screen.dispose()
    }
  }, [projectId, terminal, label])

  return (
    <div className="relative min-h-0 flex-1 overflow-hidden bg-white p-2 dark:bg-[#15131c]" dir="ltr">
      <div ref={box} className="h-full" />
      {(standing === 'lost' || standing === 'joining') && (
        <p role="status" dir="auto" className="absolute inset-x-0 bottom-2 mx-auto w-fit rounded-full bg-muted px-3 py-1 text-xs text-muted-foreground">
          {standing === 'lost' ? t('lost') : t('opening')}
        </p>
      )}
    </div>
  )
}
