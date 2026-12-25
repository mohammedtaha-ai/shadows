import { describe, expect, it } from 'vitest'
import type { ProjectStanding, StandingPlace } from '@/api/standing'
import { dayOf } from '@/app/home'
import { at, lost, open, reading, stands, stopped, task, waits, works } from '@/test/standing-fixtures'
import { begin, type Ledger, take } from './ledger'
import { type NewsKind, newsOf } from './news'

const PLANT = { id: 'p1', name: 'Plant' }
const SHOP = { id: 'p2', name: 'Shop' }

/** One browser that reads again and again; what it is told is the rows' titles, by notification. */
function browser(first: ProjectStanding[], start = 1000) {
  const read = (projects: ProjectStanding[], readAt: number) => {
    const day = dayOf(reading(projects, { read_at: readAt }))
    return { items: newsOf(day), readAt, whole: day.unread.length === 0 }
  }
  let ledger: Ledger = begin(read(first, start))
  let clock = start
  return {
    reads(projects: ProjectStanding[], { after = 60, wants = () => true, readAt }: { after?: number; wants?: (kind: NewsKind) => boolean; readAt?: number } = {}) {
      clock += after
      const answer = take(ledger, read(projects, readAt ?? clock), item => wants(item.kind), clock)
      ledger = answer.ledger
      return answer.tell === null ? null : { tag: answer.tell.tag, titles: answer.tell.items.map(item => item.row.item.title) }
    },
  }
}

const asked = (id: string, title: string, since: number) =>
  waits('permission', title, { since, at: at({ thread_id: 't1', request_id: id }) })
const drafted = (since: number) => waits('plan', 'Watering', { since, at: at({ workflow_id: 'w1', version: 1, thread_id: 't1' }) })
const turn: StandingPlace = at({ thread_id: 't1' })

describe('what is told', () => {
  it('nothing of what already stood when the person turned it on', () => {
    const tab = browser([stands(PLANT, { waiting: [asked('r1', 'Old', 900)] })])
    expect(tab.reads([stands(PLANT, { waiting: [asked('r1', 'Old', 900)] })])).toBeNull()
  })

  it('each new thing once, however many tabs read it and however often', () => {
    const tab = browser([stands(PLANT)])
    const now = [stands(PLANT, { waiting: [asked('r1', 'Run the tests', 1030)] })]
    expect(tab.reads(now)?.titles).toEqual(['Run the tests'])
    expect(tab.reads(now)).toBeNull()
    expect(tab.reads(now, { after: 86_400 })).toBeNull()
  })

  it('a second stop of the same conversation, though nobody read what came between', () => {
    const tab = browser([stands(PLANT)])
    const stop = (ended_at: number) => [stands(PLANT, { stopped: [stopped('other', 'Watering', { ended_at, at: turn })] })]
    expect(tab.reads(stop(1030))?.titles).toEqual(['Watering'])
    expect(tab.reads(stop(1030))).toBeNull()
    expect(tab.reads(stop(1100))?.titles).toEqual(['Watering'])
  })

  it('a finished try once, whatever its checks say after', () => {
    const tab = browser([stands(PLANT, { working: [works('Watering')] })])
    expect(tab.reads([stands(PLANT, { unsettled: [open('to_judge', 'Watering', { since: 1030, at: task(1) })] })])?.titles).toEqual(['Watering'])
    expect(tab.reads([stands(PLANT, { unsettled: [open('checks_not_passed', 'Watering', { since: 1100, at: task(1) })] })])).toBeNull()
  })

  it('never work that goes on', () => {
    const tab = browser([stands(PLANT)])
    expect(tab.reads([stands(PLANT, { working: [works('Watering', { quiet: true })] })])).toBeNull()
  })
})

describe('what the person did themself is not told', () => {
  it('their edit of a plan that waits; its author coming back with it is', () => {
    const tab = browser([stands(PLANT, { waiting: [drafted(900)] })])
    expect(tab.reads([stands(PLANT, { waiting: [drafted(1050)] })])).toBeNull()
    expect(tab.reads([stands(PLANT, { working: [works('Planner', { at: turn })] })])).toBeNull()
    expect(tab.reads([stands(PLANT, { waiting: [drafted(1150)] })])?.titles).toEqual(['Watering'])
  })
})

describe('what could not be read', () => {
  it('is not taken for gone, so its return is no news', () => {
    const tab = browser([stands(PLANT, { waiting: [drafted(900)] })])
    tab.reads([stands(PLANT, { unread: [lost('plans')] })])
    expect(tab.reads([stands(PLANT, { waiting: [drafted(1050)] })])).toBeNull()
  })

  it('and stood before the person turned it on stays untold when it can be read', () => {
    const tab = browser([stands(PLANT, { unread: [lost('permissions')] })])
    expect(tab.reads([stands(PLANT, { waiting: [asked('r1', 'Old', 900)] })])).toBeNull()
  })
})

it('a reading older than the last one taken says nothing', () => {
  const tab = browser([stands(PLANT)])
  tab.reads([stands(PLANT, { waiting: [asked('r1', 'New', 1030)] })])
  expect(tab.reads([stands(PLANT, { waiting: [asked('r0', 'Answered long ago', 1010)] })], { readAt: 1020 })).toBeNull()
})

it('what the person did not choose is not told later either, when they choose it', () => {
  const tab = browser([stands(PLANT)])
  const now = [stands(PLANT, { stopped: [stopped('other', 'Watering', { ended_at: 1030 })] })]
  expect(tab.reads(now, { wants: kind => kind === 'needs' })).toBeNull()
  expect(tab.reads(now)).toBeNull()
})

describe('many at once', () => {
  it('of one reading are one notification', () => {
    const tab = browser([stands(PLANT), stands(SHOP)])
    expect(tab.reads([
      stands(PLANT, { waiting: [asked('r1', 'One', 1030)], stopped: [stopped('other', 'Two', { ended_at: 1030 })] }),
      stands(SHOP, { waiting: [asked('r2', 'Three', 1031)] }),
    ])?.titles).toEqual(['One', 'Three', 'Two'])
  })

  it('within half a minute join the one just shown, without what was answered since', () => {
    const tab = browser([stands(PLANT)])
    const one = asked('r1', 'One', 1030)
    const two = asked('r2', 'Two', 1065)
    const three = asked('r3', 'Three', 1070)
    const first = tab.reads([stands(PLANT, { waiting: [one] })])
    const second = tab.reads([stands(PLANT, { waiting: [one, two] })], { after: 5 })
    expect(second).toEqual({ tag: first!.tag, titles: ['One', 'Two'] })
    expect(tab.reads([stands(PLANT, { waiting: [two, three] })], { after: 5 })).toEqual({ tag: first!.tag, titles: ['Two', 'Three'] })
    const later = tab.reads([stands(PLANT, { waiting: [two, three, asked('r4', 'Four', 1200)] })], { after: 120 })
    expect(later!.titles).toEqual(['Four'])
    expect(later!.tag).not.toBe(first!.tag)
  })
})
