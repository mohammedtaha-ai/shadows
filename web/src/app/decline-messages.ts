import { defineMessages } from '@/i18n'

/** The words of declining a proposal and of a card that sends what is written on it to its conversation. */
export const declineMessages = defineMessages({
  en: {
    decline: 'Decline',
    declineWhy: 'Decline and say why…',
    declineAndSend: 'Decline and send as my next message',
    sendOnly: 'Send as my next message',
    whyLabel: 'Why you decline it',
    whyHint: 'What should be different?',
    whyNote: 'The refusal itself carries no reason. What you write goes to the Planner’s conversation as your next message.',
    notSentYet: 'This has not reached the Planner’s conversation.',
    noConversation: 'It comes from an agent outside Shadows: no conversation here would hear a reason.',
    declinedProposal: 'I declined your proposal: {name}.\nThe reason: {reason}',
    arrived: 'Your words are in the Planner’s conversation.',
    cancel: 'Cancel',
    discard: 'Discard',
    wordsNotKept: 'This browser has no room to keep these words: a reload would lose them.',
  },
  ar: {
    decline: 'رفض',
    declineWhy: 'رفض مع ذكر السبب…',
    declineAndSend: 'رفض وإرسال السبب في رسالتي التالية',
    sendOnly: 'إرسال في رسالتي التالية',
    whyLabel: 'سبب رفضك',
    whyHint: 'ما الذي تريده مختلفًا؟',
    whyNote: 'الرفض نفسه لا يحمل سببًا. ما تكتبه يصل محادثة المخطِّط رسالةً تالية منك.',
    notSentYet: 'لم يصل هذا إلى محادثة المخطِّط بعد.',
    noConversation: 'جاء من وكيل خارج Shadows، فلا محادثة هنا يصلها السبب.',
    declinedProposal: 'رفضتُ اقتراحك: {name}.\nالسبب: {reason}',
    arrived: 'وصلت كلماتك إلى محادثة المخطِّط.',
    cancel: 'إلغاء',
    discard: 'تجاهل',
    wordsNotKept: 'لا مكان في هذا المتصفح لحفظ هذه الكلمات: إعادة تحميل الصفحة تُضيّعها.',
  },
})
