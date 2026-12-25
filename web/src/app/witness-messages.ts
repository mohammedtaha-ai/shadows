import { defineMessages } from '@/i18n'

/** The words for what a check that passed says without the work it judges. None of them is praise: a check that fails
 * without the work looks at it, and nothing more is known. */
export const witnessMessages = defineMessages({
  en: {
    fails_without: 'With this work taken out, it fails: it does look at this work.',
    passes_without: 'With this work taken out, it passes too: it proves nothing about this work.',
    stoodBefore: 'With this work taken out, it passes too: it guards what was there before.',
    // Tried or not, the reader learns only that the check passed.
    subject_is_new: 'It passed. What it would say without this work is not known: what it tests is new, and it only stops there.',
    only_called: 'It passed. It runs what this work adds, and nothing shows that it looks at the answer.',
    could_not: 'It passed. Shadows could not try it without this work: {why}',
    not_tried: 'It passed. Shadows did not try it without this work: {why}',
    // Why it could not be tried
    tests_did_not_run: 'its tests did not run then.',
    asked_back: 'somebody needed the folder first.',
    in_persons_hands: 'the work is in your hands.',
    folder_moved: 'the folder had moved on to another commit.',
    unsaved: 'these files were changed since the commit: {files}',
    not_plain_files: 'some of its files are links, or have names that this system cannot tell apart.',
    too_many_files: 'it changes too many files.',
    in_use: 'a program has these files open: {files}',
    timed_out: 'it did not end in time.',
    did_not_start: 'it did not start.',
    not_put_back: 'some files could not be put back yet, and Shadows tries again at its next step in this work: {files}',
    failed: 'something went wrong on the way.',
    // Why it was not tried
    no_tests_of_the_work: 'it names no test file that this work wrote or changed.',
    only_words: 'only words changed.',
    shared_folder: 'the work is in your own folder, and Shadows takes no file out of it.',
    nothing_else_changed: 'the work changed nothing but tests.',
  },
  ar: {
    fails_without: 'إذا أُخرج هذا العمل فشل الفحص، فهو ينظر فعلًا في هذا العمل.',
    passes_without: 'إذا أُخرج هذا العمل نجح الفحص أيضًا، فهو لا يثبت شيئًا عن هذا العمل.',
    stoodBefore: 'إذا أُخرج هذا العمل نجح الفحص أيضًا، فهو يحرس ما كان موجودًا من قبل.',
    subject_is_new: 'نجح الفحص. ولا يُعرف ماذا يقول بدون هذا العمل، لأن ما يختبره جديد، فيتوقف عند غيابه فقط.',
    only_called: 'نجح الفحص. وهو يشغّل ما أضافه هذا العمل، ولا يظهر أنه ينظر في النتيجة.',
    could_not: 'نجح الفحص. ولم يستطع Shadows تجربته بدون هذا العمل: {why}',
    not_tried: 'نجح الفحص. ولم يجرّبه Shadows بدون هذا العمل: {why}',
    tests_did_not_run: 'لم تعمل اختباراته حينها.',
    asked_back: 'احتاج أحد إلى المجلد قبل ذلك.',
    in_persons_hands: 'العمل بين يديك.',
    folder_moved: 'انتقل المجلد إلى إيداع آخر.',
    unsaved: 'تغيّرت هذه الملفات بعد الإيداع: {files}',
    not_plain_files: 'بعض ملفاته روابط، أو لها أسماء لا يميّز هذا النظام بينها.',
    too_many_files: 'يغيّر ملفات كثيرة جدًا.',
    in_use: 'هذه الملفات مفتوحة في برنامج: {files}',
    timed_out: 'لم ينتهِ في وقته.',
    did_not_start: 'لم يبدأ.',
    not_put_back: 'لم يمكن إرجاع بعض الملفات بعد، وسيحاول Shadows ثانيةً في خطوته التالية في هذا العمل: {files}',
    failed: 'حدث خطأ في أثناء ذلك.',
    no_tests_of_the_work: 'لا يسمّي ملف اختبار كتبه هذا العمل أو غيّره.',
    only_words: 'لم يتغيّر إلا كلام.',
    shared_folder: 'العمل في مجلدك أنت، ولا يُخرج Shadows منه أي ملف.',
    nothing_else_changed: 'لم يغيّر العمل إلا اختبارات.',
  },
})
