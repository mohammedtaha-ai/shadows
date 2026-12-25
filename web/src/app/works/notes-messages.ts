import { defineMessages } from '@/i18n'

/** A person's notes on lines of a work's files. */
export const notesMessages = defineMessages({
  en: {
    count: 'notes: {n}',
    onLine: 'Your note on line {n}',
    onLines: 'Your note on lines {from} to {to}',
    onOut: 'Your note on a line that was taken out',
    goesLater: 'The agent gets it when you send this work back.',
    done: 'Done',
    change: 'Change',
    remove: 'Remove',
    copy: 'Copy this note',
    notKept: 'This browser has no room to keep this note: loading the page again would lose it.',
    moved: 'This was line {n} when you wrote it.',
    earlier: 'You wrote this on the result before this one.',
    goneHere: 'You wrote this on lines that are no longer part of what it changed:',
    // Where the work is sent back
    yours: 'Your notes on its lines',
    reading: 'Finding the lines of your notes in the work as it is now. You can send after that.',
    gone: 'These lines are no longer part of what it changed. This note stays here and is not sent.',
    unread: 'Whether these lines are still there could not be read. This note stays here and is not sent.',
    sendAnyway: 'Send it all the same',
    tooLong: 'This is more than one message can carry. Nothing was sent and nothing is lost: make it shorter, or remove a note.',
    // Read by the agent, beside the file and the line
    sentOut: 'taken out, with the number it had before',
    sentGone: 'these lines are no longer there',
  },
  ar: {
    count: 'ملاحظات: {n}',
    onLine: 'ملاحظتك على السطر {n}',
    onLines: 'ملاحظتك على الأسطر من {from} إلى {to}',
    onOut: 'ملاحظتك على سطر أُزيل',
    goesLater: 'تصل إلى الوكيل عند إعادة هذا العمل إليه.',
    done: 'تم',
    change: 'تعديل',
    remove: 'إزالة',
    copy: 'نسخ هذه الملاحظة',
    notKept: 'لا مكان في هذا المتصفح لحفظ هذه الملاحظة: إعادة تحميل الصفحة تُضيّعها.',
    moved: 'كان هذا السطر {n} وقت كتابتها.',
    earlier: 'كُتبت هذه على النتيجة السابقة لهذه.',
    goneHere: 'كتبت هذا على أسطر لم تعد ضمن ما غيّره هذا العمل:',
    yours: 'ملاحظاتك على أسطره',
    reading: 'يجري البحث عن أسطر ملاحظاتك في العمل كما هو الآن. بعدها يمكنك الإرسال.',
    gone: 'لم تعد هذه الأسطر ضمن ما غيّره هذا العمل. تبقى هذه الملاحظة هنا ولا تُرسل.',
    unread: 'تعذّرت معرفة هل ما زالت هذه الأسطر موجودة. تبقى هذه الملاحظة هنا ولا تُرسل.',
    sendAnyway: 'إرسالها رغم ذلك',
    tooLong: 'هذا أكثر مما تحمله رسالة واحدة. لم يُرسل شيء ولم يضع شيء: المطلوب اختصاره أو إزالة ملاحظة.',
    sentOut: 'أُزيل، وهذا رقمه قبل ذلك',
    sentGone: 'لم تعد هذه الأسطر موجودة',
  },
})

export type NoteMessage = keyof typeof notesMessages.en
