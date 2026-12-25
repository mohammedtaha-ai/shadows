import { defineMessages } from '@/i18n'

/** What a conversation or a task goes without until the person answers. */
export const waitsMessages = defineMessages({
  en: {
    withheld: 'This conversation opened without the Claude Code settings in the project’s files. They start programs or allow actions by themselves, so they wait for your answer.',
    ask: 'The project’s files carry Claude Code settings that start programs or allow actions by themselves. The agent works without them until you answer.',
    setup: 'An agent wrote this project’s setup script. No task starts until you have read it.',
    git: 'This project folder’s own Git settings make Git run programs. No work starts here until you accept them.',
    gitRefused: 'You refused the programs this project folder makes Git run, so no work starts here.',
    look: 'Look and answer',
    read: 'Read the script',
    settingsUnread: 'Whether the project’s files ask for anything could not be read.',
    setupUnread: 'Whether a setup script waits for you could not be read.',
  },
  ar: {
    withheld: 'فُتحت هذه المحادثة من دون إعدادات Claude Code التي في ملفات المشروع. تشغّل برامج أو تسمح بأفعال من تلقاء نفسها، فهي تنتظر إجابتك.',
    ask: 'تحمل ملفات المشروع إعدادات لـ Claude Code تشغّل برامج أو تسمح بأفعال من تلقاء نفسها. يعمل الوكيل من دونها إلى أن تجيب.',
    setup: 'كتب وكيل نص التهيئة لهذا المشروع. لا تبدأ أي مهمة حتى تقرأه.',
    git: 'إعدادات Git الخاصة بمجلد هذا المشروع تجعل Git يشغّل برامج. لا يبدأ أي عمل هنا حتى تقبلها.',
    gitRefused: 'رفضت البرامج التي يجعل مجلد هذا المشروع Git يشغّلها، فلا يبدأ أي عمل هنا.',
    look: 'انظر وأجب',
    read: 'اقرأ النص',
    settingsUnread: 'تعذّر أن نعرف هل تطلب ملفات المشروع شيئًا.',
    setupUnread: 'تعذّر أن نعرف هل ينتظرك نص تهيئة.',
  },
})
