import { defineMessages } from '@/i18n'

/** The words for where a task stands. One state has one name on every page. */
export const taskStateMessages = defineMessages({
  en: {
    not_started: 'Not started',
    working: 'Working',
    begun: 'Begun, not finished',
    waits_for_review: 'Waits for review',
    check_failed: 'A check did not pass',
    failed: 'Failed',
    stopped: 'Stopped',
    interrupted: 'Cut by a restart',
    handed_back: 'Back to you',
    done: 'Done',
    done_unpassed: 'Done, but a check did not pass',
    unread: 'Not read yet',
    unreadable: 'Could not be read',
    attemptCommitted: 'Committed',
  },
  ar: {
    not_started: 'لم تبدأ',
    working: 'قيد التنفيذ',
    begun: 'بدأت ولم تنتهِ',
    waits_for_review: 'تنتظر المراجعة',
    check_failed: 'لم ينجح فحص',
    failed: 'فشلت',
    stopped: 'أُوقفت',
    interrupted: 'قطعتها إعادة التشغيل',
    handed_back: 'عادت إليك',
    done: 'مكتملة',
    done_unpassed: 'مكتملة، ولم ينجح فحص',
    unread: 'لم تُقرأ بعد',
    unreadable: 'تعذّرت قراءتها',
    attemptCommitted: 'حُفظ عملها',
  },
})
