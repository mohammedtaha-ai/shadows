import { defineMessages } from '@/i18n'

/** The project's terminals in the side panel. */
export const terminalMessages = defineMessages({
  en: {
    name: 'Terminal {number}',
    reading: 'Reading terminals…',
    terminals: 'Terminals',
    about: 'Your own shell in the project’s folder, with its variables and secrets. The agents do not see it.',
    opening: 'Opening…',
    open: 'Open a terminal',
    openTerminals: 'Open terminals',
    close: 'Close {name}',
    closeNote: 'Close, ending what runs in it',
    closeAsk: 'Close {name}?',
    closeWarning: 'Anything still running in it ends, and what it printed is gone.',
    closeIt: 'Close the terminal',
    closing: 'Closing…',
    new: 'New terminal',
    lost: 'Connection lost. Joining again…',
  },
  ar: {
    name: 'الطرفية {number}',
    reading: 'جارٍ قراءة الطرفيات…',
    terminals: 'الطرفيات',
    about: 'طرفيتك الخاصة في مجلد المشروع، بمتغيراته وأسراره. لا يراها الوكلاء.',
    opening: 'جارٍ الفتح…',
    open: 'فتح طرفية',
    openTerminals: 'الطرفيات المفتوحة',
    close: 'إغلاق {name}',
    closeNote: 'إغلاق، مع إنهاء ما يعمل فيها',
    closeAsk: 'إغلاق {name}؟',
    closeWarning: 'سيتوقف كل ما يعمل فيها، ويختفي ما طبعته.',
    closeIt: 'إغلاق الطرفية',
    closing: 'جارٍ الإغلاق…',
    new: 'طرفية جديدة',
    lost: 'انقطع الاتصال. جارٍ الاتصال من جديد…',
  },
})
