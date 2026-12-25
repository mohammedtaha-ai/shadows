// One job: what is open in the analysis or no longer fits the map, which Core writes in English, in the page's language.

import { useCallback } from 'react'
import { type Locale, useLocale } from '@/i18n'
import { type CoreSentence, sayOf } from '../core-words'

const FIELDS: Record<string, string> = {
  purpose: 'لم يُعتمد الغرض بعد.', users: 'لم يُعتمد المستخدمون بعد.', goals: 'لم تُعتمد الأهداف بعد.',
  boundaries: 'لم تُعتمد الحدود بعد.', 'technical direction': 'لم يُعتمد التوجّه التقني بعد.',
}

/** Core's sentences (core-design, the analysis and the map's rules), each with what it says here of the names in it. */
const POINTS: Record<Exclude<Locale, 'en'>, readonly CoreSentence[]> = {
  ar: [
    ...Object.entries(FIELDS).map(([field, say]): CoreSentence => [new RegExp(`^no ${field} approved yet$`), () => say]),
    [/^no technology chosen yet$/, () => 'لم تُختر تقنية بعد.'],
    [/^no table yet$/, () => 'لا جدول بعد.'],
    [/^no business flow yet$/, () => 'لا مسار عمل بعد.'],
    [/^no screen yet$/, () => 'لا شاشة بعد.'],
    [/^no name, colours or type yet$/, () => 'لا اسم ولا ألوان ولا خطوط بعد.'],
    [/^no colours yet$/, () => 'لا ألوان بعد.'],
    [/^no fonts yet$/, () => 'لا خطوط بعد.'],
    [/^no map yet: it comes once the design is agreed$/, () => 'لا خريطة بعد: تأتي بعد الاتفاق على التصميم.'],
    [/^(?<n>\d+) directions wait for the person to choose one$/, name => `اتجاهات تنتظر اختيارك واحدًا منها: ${name('n')}.`],
    [/^(?<text>.+) on (?<under>.+) is hard to read in the light scheme \((?<ratio>[\d.]+):1, below (?<least>[\d.]+):1\)$/,
      name => `${name('text')} على ${name('under')} صعب القراءة في المظهر الفاتح: التباين ${name('ratio')} وأقل المقبول ${name('least')}.`],
    [/^(?<text>.+) on (?<under>.+) is hard to read in the dark scheme \((?<ratio>[\d.]+):1, below (?<least>[\d.]+):1\)$/,
      name => `${name('text')} على ${name('under')} صعب القراءة في المظهر الداكن: التباين ${name('ratio')} وأقل المقبول ${name('least')}.`],
    [/^(?<one>.+) does not say why it was chosen$/, name => `لم يُذكر سبب اختيار ${name('one')}.`],
    [/^(?<one>.+) has no primary key$/, name => `لا مفتاح أساسي للجدول ${name('one')}.`],
    [/^no flow writes (?<one>.+)$/, name => `لا مسار عمل يكتب في ${name('one')}.`],
    [/^(?<one>.+) is related to `(?<other>.+)`, which is no table$/, name => `${name('one')} مرتبط بـ ${name('other')}، ولا جدول بهذا الاسم.`],
    [/^(?<one>.+) and (?<other>.+) are many to many with no joining table$/, name => `علاقة كثير بكثير بين ${name('one')} و${name('other')} بلا جدول يربطهما.`],
    [/^(?<one>.+) says nothing about what can fail$/, name => `لا يذكر ${name('one')} ما قد يفشل.`],
    [/^(?<one>.+) reads `(?<other>.+)`, which is no table$/, name => `${name('one')} يقرأ من ${name('other')}، ولا جدول بهذا الاسم.`],
    [/^(?<one>.+) writes `(?<other>.+)`, which is no table$/, name => `${name('one')} يكتب في ${name('other')}، ولا جدول بهذا الاسم.`],
    [/^(?<one>.+) uses `(?<other>.+)`, which is no screen$/, name => `${name('one')} يستخدم ${name('other')}، ولا شاشة بهذا الاسم.`],
    [/^no flow reaches (?<one>.+)$/, name => `لا مسار عمل يصل إلى ${name('one')}.`],
    [/^(?<n>\d+) screens have no approved mockup: (?<all>.+)$/, name => `شاشات بلا نموذج معتمد (${name('n')}): ${name('all')}.`],
    [/^(?<one>.+) has no approved mockup$/, name => `لا نموذج معتمد للشاشة ${name('one')}.`],
    [/^no (?<part>\S+) part$/, name => `لا جزء من نوع ${name('part')}.`],
    [/^(?<one>.+) serves (?<item>\S+), which was removed$/, name => `الجزء ${name('one')} يخدم ${name('item')}، وقد أُزيل.`],
    [/^(?<one>.+): (?<item>\S+) changed since the part was reviewed$/, name => `الجزء ${name('one')}: تغيّر ${name('item')} بعد مراجعته.`],
    [/^(?<item>\S+) is served by no part$/, name => `لا جزء يخدم ${name('item')}.`],
  ],
}

/** A point none of these match stays as Core wrote it. */
export function openPoint(locale: Locale, point: string): string {
  return (locale === 'en' ? null : sayOf(POINTS[locale], point)) ?? point
}

export function useOpenPoint(): (point: string) => string {
  const { locale } = useLocale()
  return useCallback(point => openPoint(locale, point), [locale])
}
