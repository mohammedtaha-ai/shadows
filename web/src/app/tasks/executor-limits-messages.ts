import { defineMessages } from '@/i18n'

/** What holds an executor, said where a task is started. */
export const executorLimitsMessages = defineMessages({
  en: {
    asksNothing: 'The executor does not ask you while it works: what it asks permission for is refused, and it goes on without it.',
    writes: 'It may write',
    writesMore: '{count} more',
    writesNothing: 'It may not write any file.',
    checked: 'A commit that changes anything else is not accepted.',
    stops: 'It stops when the work is committed, or when the contract cannot be built as written; then the Planner decides.',
  },
  ar: {
    asksNothing: 'لا يسألك المنفِّذ أثناء عمله: ما يطلب الإذن به يُرفض ويكمل من دونه.',
    writes: 'يُسمح له بالكتابة في',
    writesMore: 'و{count} غيرها',
    writesNothing: 'لا يُسمح له بكتابة أي ملف.',
    checked: 'وأي إيداع يغيّر غير ذلك لا يُقبل.',
    stops: 'يتوقف حين يودع عمله، أو حين يتعذّر تنفيذ العقد كما كُتب، وعندها يقرر المخطِّط.',
  },
})
