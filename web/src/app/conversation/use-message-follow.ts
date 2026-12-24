// One job: where the transcript is scrolled — following the end while the reader is there, holding
// the reading position across a prepend, loading the next range near an edge and landing on a
// linked entry. The virtualizer measures; this hook alone chooses the scroll targets.

import { useVirtualizer } from '@tanstack/react-virtual'
import { useLocation } from '@tanstack/react-router'
import { type UIEvent, useCallback, useEffect, useLayoutEffect, useRef, useState } from 'react'
import { boxKeys, itemCovering, LARGE_RUN, type TranscriptItem } from './transcript-items'
import type { TranscriptState } from './transcript-window'
import type { EntryHistoryView } from './use-entry-history'

const PINNED_GAP = 48
const EDGE = 160
const ESTIMATE_TOOL = 56
const ESTIMATE_ROW = 112
/** How long the return to the live end takes, and the ease it follows. */
const JUMP_MS = 260
/** How many ranges are read looking for a linked request. A live one is at the head or just behind it. */
const REQUEST_READS = 4
/** How often a landing starts over when it ended before its row was drawn. */
const LAND_TRIES = 5
const easeOut = (p: number) => 1 - (1 - p) ** 3
const nextFrame = () => new Promise<void>((resolve) => requestAnimationFrame(() => resolve()))

const gapOf = (element: HTMLElement | null) =>
  element === null ? Infinity : Math.max(0, element.scrollHeight - element.scrollTop - element.clientHeight)

export function useMessageFollow(
  threadId: string,
  history: EntryHistoryView | undefined,
  items: readonly TranscriptItem[],
  state: TranscriptState,
) {
  const scroller = useRef<HTMLDivElement>(null)
  const location = useLocation()
  const [detached, setDetached] = useState(false)
  const [seeking, setSeeking] = useState(false)
  const [missing, setMissing] = useState(false)
  const [measurable, setMeasurable] = useState(false)
  const anchor = useRef<{ key: string; offset: number } | null>(null)
  const landed = useRef<string | null>(null)
  const sought = useRef<string | null>(null)
  // A return to the end is one gesture: a newer one, the reader's own input or leaving ends it.
  const jumpGeneration = useRef(0)
  const jumping = useRef(false)

  const virtualizer = useVirtualizer<HTMLDivElement, HTMLLIElement>({
    count: items.length,
    getScrollElement: () => scroller.current,
    getItemKey: (index) => items[index]?.key ?? index,
    estimateSize: (index) => {
      const item = items[index]
      return item?.type === 'turn-member' || (item?.type === 'row' && item.row.kind === 'tools') ? ESTIMATE_TOOL : ESTIMATE_ROW
    },
    overscan: 6,
    paddingStart: 32,
    paddingEnd: 32,
    anchorTo: 'end',
    followOnAppend: false,
    scrollEndThreshold: PINNED_GAP,
  })

  // Once the scroller has had a size the list stays virtual: a pane hidden for a moment must not
  // mount the whole thread. Before that (and where nothing can be laid out) every item is drawn.
  useLayoutEffect(() => {
    const element = scroller.current
    if (element === null) return
    const update = () => { if (element.clientHeight > 0) setMeasurable(true) }
    update()
    const observer = new ResizeObserver(update)
    observer.observe(element)
    return () => observer.disconnect()
  }, [])

  const lastKey = items.at(-1)?.key
  // Follow the end while the reader is there. Without a layout the plain list keeps the earlier rule.
  useLayoutEffect(() => {
    const element = scroller.current
    if (element === null || detached || seeking || items.length === 0) return
    if (!measurable) element.scrollTop = element.scrollHeight
  })
  useLayoutEffect(() => {
    if (!measurable || detached || seeking || items.length === 0) return
    virtualizer.scrollToEnd({ behavior: 'instant' })
  // The end moves when a row arrives, not when one grows: the virtualizer anchors a growing last row.
  // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [measurable, lastKey, items.length, detached, seeking])

  // A prepend keeps the first visible row where it was.
  useLayoutEffect(() => {
    const held = anchor.current
    if (held === null || !measurable) return
    const index = items.findIndex((item) => item.key === held.key)
    const row = virtualizer.measurementsCache[index]
    if (index < 0 || row === undefined) return
    anchor.current = null
    const target = row.start + held.offset
    if (Math.abs((scroller.current?.scrollTop ?? 0) - target) > 1) virtualizer.scrollToOffset(target, { behavior: 'instant' })
  }, [items, measurable, virtualizer])

  const holdPosition = useCallback(() => {
    const element = scroller.current
    const first = virtualizer.getVirtualItems().find((row) => row.end > (element?.scrollTop ?? 0))
    if (element !== null && first !== undefined) anchor.current = { key: String(first.key), offset: element.scrollTop - first.start }
  }, [virtualizer])

  const cancelJump = useCallback(() => {
    jumpGeneration.current += 1
    if (!jumping.current) return
    jumping.current = false
    virtualizer.cancelScroll()
  }, [virtualizer])

  // The reader's own input wins over a return to the end in flight; the scroller's own scroll events do not.
  useEffect(() => {
    const element = scroller.current
    if (element === null) return
    const yieldToReader = () => { if (jumping.current) cancelJump() }
    const events = ['wheel', 'touchstart', 'pointerdown', 'keydown'] as const
    for (const name of events) element.addEventListener(name, yieldToReader, { passive: true })
    return () => {
      for (const name of events) element.removeEventListener(name, yieldToReader)
      cancelJump()
    }
  }, [cancelJump])

  const onScroll = useCallback((event: UIEvent<HTMLDivElement>) => {
    if (jumping.current) return
    const element = event.currentTarget
    const gap = gapOf(element)
    setDetached(gap >= PINNED_GAP)
    // Nothing loads from a layout that has no size yet.
    if (element.clientHeight === 0 || history === undefined) return
    if (element.scrollTop < EDGE && history.hasOlder && !history.loadingOlder) {
      holdPosition()
      void history.loadOlder()
    }
    if (gap < EDGE && history.hasNewer) void history.loadNewer()
  }, [history, holdPosition])

  // A link to an entry: open what holds it, read its window if it is not loaded, then land on it.
  const pathname = location.pathname
  const hash = location.hash.replace(/^#/, '')
  const linked = /^entry-(\d+)$/.exec(hash)?.[1]
  // A link to a permission request names the request; the entry that asks it gives the place.
  const asked = /^permission-(.+)$/.exec(hash)?.[1]
  const entries = history?.data
  const ordinal = asked !== undefined
    ? entries?.find((entry) => entry.kind === 'PermissionAsked' && entry.card?.request_id === asked)?.ordinal
    : linked === undefined ? undefined : Number(linked)
  const seek = history?.seek
  const loaded = history === undefined || history.data !== undefined
  const searched = useRef({ key: '', reads: 0 })
  const { hasOlder = false, hasNewer = false, loadingOlder = false, loadOlder, returnToHead } = history ?? {}
  useEffect(() => {
    const key = `${pathname}#${hash}`
    if (asked === undefined || ordinal !== undefined || entries === undefined || loadingOlder || landed.current === key) return
    if (searched.current.key !== key) searched.current = { key, reads: 0 }
    // Counted whether it answers or fails, so a daemon that is away is not asked for ever.
    const more = searched.current.reads < REQUEST_READS ? hasNewer ? returnToHead : hasOlder ? loadOlder : undefined : undefined
    if (more === undefined) { setMissing(true); return }
    searched.current.reads += 1
    void more()
  }, [asked, ordinal, entries, hasOlder, hasNewer, loadingOlder, loadOlder, returnToHead, pathname, hash])
  /** The landing in flight: it is this page's while `generation` is the current one. */
  const landing = useRef({ key: '', at: -1, generation: -1 })
  // From the person's first act after following the link, the view and the keyboard are theirs.
  const touched = useRef(false)
  useLayoutEffect(() => {
    touched.current = false
    const touch = () => {
      if (touched.current) return
      touched.current = true
      if (landed.current !== `${pathname}#${hash}` && landing.current.generation === jumpGeneration.current) virtualizer.cancelScroll()
    }
    const events = ['pointerdown', 'keydown', 'wheel', 'touchstart'] as const
    for (const name of events) window.addEventListener(name, touch, { capture: true, passive: true })
    return () => { for (const name of events) window.removeEventListener(name, touch, { capture: true }) }
  }, [pathname, hash, virtualizer])
  /** Puts the keyboard on the linked request, one Tab from its options, while nothing else holds it. */
  const holdRequest = useCallback(() => {
    if (asked === undefined || touched.current) return
    if (document.activeElement !== null && document.activeElement !== document.body) return
    scroller.current?.querySelector<HTMLElement>(`#entry-${ordinal} [data-permission-request]`)?.focus({ preventScroll: true })
  }, [asked, ordinal])
  // As soon as the row is drawn, not when the scroll has settled: a list that fits its view never
  // scrolls, and its command ends seconds later. And again when the row is drawn anew, which takes
  // the focus away with it and says so in no event.
  useEffect(() => {
    const key = `${pathname}#${hash}`
    if (landed.current === key || (landing.current.key === key && landing.current.generation === jumpGeneration.current)) holdRequest()
  })

  useLayoutEffect(() => {
    const key = `${pathname}#${hash}`
    if (ordinal === undefined) {
      if (asked === undefined) { landed.current = null; sought.current = null; setMissing(false) }
      return
    }
    if (landed.current === key || !loaded) return
    const index = itemCovering(items, ordinal)
    const under = landing.current
    if (under.key === key && under.at === index && under.generation === jumpGeneration.current) return
    cancelJump()
    const item = items[index]
    if (item === undefined) {
      if (seek === undefined || sought.current === key) { if (sought.current === key) setMissing(true); return }
      sought.current = key
      setSeeking(true)
      setDetached(true)
      void seek(ordinal).finally(() => setSeeking(false))
      return
    }
    setMissing(false)
    setDetached(true)
    if (item.type === 'turn' || item.type === 'turn-head') {
      // The box holding it is folded: open it, and the rows it holds arrive as items.
      state.choose(boxKeys(item.block), true)
      if (item.type === 'turn-head' || item.block.summary.tools <= LARGE_RUN) landOn(index)
      return
    }
    landOn(index)

    function landOn(at: number) {
      // The plain list is about to turn virtual, which draws its rows anew: land on those.
      if (!measurable && (scroller.current?.clientHeight ?? 0) > 0) return
      const reach = () => {
        landed.current = key
        if (touched.current) return
        scroller.current?.querySelector(`#entry-${ordinal}`)?.scrollIntoView({ block: 'center' })
        holdRequest()
      }
      if (!measurable) { reach(); return }
      const generation = jumpGeneration.current
      landing.current = { key, at, generation }
      const go = (tries: number) => virtualizer.scrollToIndex(at, { align: 'center', behavior: 'instant', onSettled: () => {
        // Another link, a return to the end or another page has taken over.
        if (generation !== jumpGeneration.current) return
        // Ended before its row was drawn, which reached nothing.
        const drawn = scroller.current?.querySelector(`[data-index="${at}"]`) != null
        if (!drawn && tries > 1 && !touched.current) { requestAnimationFrame(() => { if (generation === jumpGeneration.current) go(tries - 1) }); return }
        // Measuring moved the row once the neighbours were drawn: land again on the real element.
        reach()
      } })
      go(LAND_TRIES)
    }
  }, [items, loaded, pathname, hash, asked, ordinal, seek, state, measurable, virtualizer, cancelJump, holdRequest])

  const jump = useCallback(async () => {
    const generation = ++jumpGeneration.current
    // A link still being looked for is given up: the reader asked for the end.
    landed.current = `${pathname}#${hash}`
    sought.current = landed.current
    jumping.current = true
    if (history?.hasNewer === true) await history.returnToHead()
    // The rows of the newest range are measured before anything scrolls to them.
    await nextFrame()
    const element = scroller.current
    if (generation !== jumpGeneration.current || element === null) return
    if (!measurable) {
      // Nothing can be laid out: the plain list is at its end when its scroll height is.
      element.scrollTop = element.scrollHeight
      jumping.current = false
      setDetached(false)
      return
    }
    const finish = () => virtualizer.scrollToEnd({ behavior: 'instant', onSettled: (reached) => {
      if (generation !== jumpGeneration.current) return
      jumping.current = false
      setDetached(!reached || gapOf(scroller.current) >= PINNED_GAP)
    } })
    if (window.matchMedia?.('(prefers-reduced-motion: reduce)').matches === true) { finish(); return }
    const start = element.scrollTop
    const began = performance.now()
    const frame = (now: number) => {
      if (generation !== jumpGeneration.current) return
      const progress = Math.min(1, (now - began) / JUMP_MS)
      // The end keeps moving while rows are measured and the reply grows: aim at where it is now.
      const maxNow = element.scrollHeight - element.clientHeight
      virtualizer.scrollToOffset(start + (maxNow - start) * easeOut(progress), { behavior: 'instant' })
      if (progress < 1) requestAnimationFrame(frame)
      else finish()
    }
    requestAnimationFrame(frame)
  }, [history, hash, pathname, virtualizer, measurable])

  return { scroller, virtualizer, measurable, detached, seeking, missing, onScroll, jump, threadId }
}
