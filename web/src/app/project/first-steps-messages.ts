import { defineMessages } from '@/i18n'

/** The first steps of a folder that already holds work, and the words each one puts in the box. */
export const firstStepsMessages = defineMessages({
  en: {
    title: 'Where to start',
    about: 'This folder already holds files, so there are two ways to start.',
    unsent: 'The words go into your message box. Nothing is sent until you send it.',
    read: 'Start with reading the code',
    aboutRead: 'The Planner reads, changes nothing, and proposes what the project is. A plan with tasks also needs a map and a roadmap after that.',
    readWords: 'Read the code in this folder, then tell me in plain words what this project is, whom it serves and how it is built. Change nothing. Then propose its vision, so that I can correct it.',
    change: 'Start with one small change',
    aboutChange: 'You say what to change, and the Planner does it in the conversation. This needs no plan.',
    changeWords: 'Make one small change in this project now, without a plan. Read only what it touches, and tell me at the end what you changed.\n\nThe change: ',
    held: 'Your message box already holds words, so nothing was put there.',
    open: 'Open the box',
    looking: 'Looking into the folder…',
    unread: 'Whether this folder holds files could not be read.',
  },
  ar: {
    title: 'من أين تبدأ',
    about: 'في هذا المجلد ملفات من قبل، فأمامك طريقان للبدء.',
    unsent: 'تُوضع الكلمات في صندوق رسالتك، ولا يُرسل شيء حتى ترسله أنت.',
    read: 'ابدأ بقراءة الشيفرة',
    aboutRead: 'يقرأ المخطِّط ولا يغيّر شيئًا، ثم يقترح ما هو المشروع. والخطة ذات المهام تحتاج بعد ذلك إلى خريطة وخارطة طريق.',
    readWords: 'اقرأ الشيفرة في هذا المجلد، ثم قل لي بكلمات بسيطة ما هذا المشروع، ومن يخدم، وكيف بُني. لا تغيّر شيئًا. ثم اقترح رؤيته لأصحّحها.',
    change: 'ابدأ بتغيير صغير',
    aboutChange: 'تقول ما تريد تغييره، وينفّذه المخطِّط في المحادثة. لا يحتاج هذا إلى خطة.',
    changeWords: 'نفّذ الآن تغييرًا صغيرًا واحدًا في هذا المشروع، من غير خطة. اقرأ ما يمسّه فقط، وقل لي في النهاية ماذا غيّرت.\n\nالتغيير: ',
    held: 'في صندوق رسالتك كلمات، فلم يُوضع فيه شيء.',
    open: 'افتح الصندوق',
    looking: 'جارٍ النظر في المجلد…',
    unread: 'تعذّرت معرفة هل في هذا المجلد ملفات.',
  },
})
