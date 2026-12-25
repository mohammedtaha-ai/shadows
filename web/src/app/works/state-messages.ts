import { defineMessages } from '@/i18n'

/** Where a work stands, told as what happens to the person's files. */
export const stateMessages = defineMessages({
  en: {
    opening: 'Getting its files ready',
    open: 'Being worked on',
    ready: 'Waits for your decision',
    held: 'Not let in yet',
    applying: 'Coming into your files',
    applied: 'In your files',
    undone: 'Taken back out',
    rejected: 'Rejected',
    deleted: 'Its copy is deleted',
    work: 'Work {n}',
  },
  ar: {
    opening: 'تُجهَّز ملفاته',
    open: 'قيد العمل',
    ready: 'ينتظر قرارك',
    held: 'لم يدخل بعد',
    applying: 'يدخل إلى ملفاتك',
    applied: 'في ملفاتك',
    undone: 'أُخرج من ملفاتك',
    rejected: 'مرفوض',
    deleted: 'حُذفت نسخته',
    work: 'العمل {n}',
  },
})
