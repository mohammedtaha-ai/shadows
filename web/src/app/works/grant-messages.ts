import { defineMessages } from '@/i18n'

/** Letting one agent write straight into the person's folder, for one work. */
export const grantMessages = defineMessages({
  en: {
    title: 'Let {agent} write in your folder?',
    about: 'What it writes goes straight into your own files, with no copy and nothing to accept first. This is for this one work, and you can withdraw it at any time.',
    agent: 'Agent',
    work: 'Work',
    paths: 'Where it may write',
    pathsHint: 'One path on each line, from the project’s folder. A folder includes its contents. Direct mode cannot prevent other writes. If a file tool reports an edit outside these paths, we stop the agent and show the file. Shell commands can write undetected.',
    pathsNone: 'Name at least one path.',
    ends: 'The permission ends',
    withWork: 'when this work ends',
    atTime: 'at a time, even if the work goes on',
    time: 'End time',
    timePast: 'Choose a time that has not passed.',
    give: 'Let it write in my folder',
    giving: 'Giving the permission…',
  },
  ar: {
    title: 'هل تسمح لـ {agent} بالكتابة في مجلدك؟',
    about: 'ما يكتبه يدخل إلى ملفاتك مباشرة، بلا نسخة وبلا قبول قبله. هذا لهذا العمل وحده، ويمكنك سحبه في أي وقت.',
    agent: 'الوكيل',
    work: 'العمل',
    paths: 'أين يجوز أن يكتب',
    pathsHint: 'مسار في كل سطر، بدءًا من مجلد المشروع. يشمل المجلد كل ما فيه. الوضع المباشر لا يمنع الكتابة خارج هذه المسارات. إذا أبلغت أداة الملفات عن تعديل خارجها نوقف الوكيل ونعرض اسم الملف. قد تكتب أوامر الطرفية دون أن نرصدها.',
    pathsNone: 'اذكر مسارًا واحدًا على الأقل.',
    ends: 'ينتهي الإذن',
    withWork: 'حين ينتهي هذا العمل',
    atTime: 'في وقت محدد، حتى لو استمر العمل',
    time: 'وقت الانتهاء',
    timePast: 'اختر وقتًا لم يمضِ.',
    give: 'السماح بالكتابة في مجلدي',
    giving: 'جارٍ منح الإذن…',
  },
})
