import { defineMessages } from '@/i18n'

/** Where a work stands, told as what happens to the person's files. */
export const stateMessages = defineMessages({
  en: {
    opening: 'Getting its files ready',
    open: 'Being worked on',
    yours: 'In your hands',
    stopped: 'Its agent stopped',
    ready: 'Waits for your decision',
    held: 'Not let in yet',
    checking: 'Its checks are running',
    applying: 'Coming into your files',
    applied: 'In your files',
    applied_over: 'In your files despite its checks',
    undone: 'Taken back out',
    rejected: 'Rejected',
    deleted: 'Its copy is deleted',
    unknown: 'Not known to this page',
    work: 'Work {n}',
  },
  ar: {
    opening: 'تُجهَّز ملفاته',
    open: 'قيد العمل',
    yours: 'بين يديك',
    stopped: 'توقّف وكيله',
    ready: 'ينتظر قرارك',
    held: 'لم يدخل بعد',
    checking: 'تعمل فحوصه الآن',
    applying: 'يدخل إلى ملفاتك',
    applied: 'في ملفاتك',
    applied_over: 'في ملفاتك رغم فحوصه',
    undone: 'أُخرج من ملفاتك',
    rejected: 'مرفوض',
    deleted: 'حُذفت نسخته',
    unknown: 'لا تعرفه هذه الصفحة',
    work: 'العمل {n}',
  },
})
