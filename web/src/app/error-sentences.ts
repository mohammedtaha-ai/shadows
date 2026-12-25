// One job: what a failed call says first where the page is not in the daemon's own language.

import { ApiError } from '@/api/error'
import { heldBy, type HeldBy } from '@/api/runs'
import { taskLabel } from '@/api/task-label'
import type { Locale } from '@/i18n'

type Code = Extract<ApiError['problem'], { kind: 'daemon' }>['code']
/** The daemon writes English, so an English page shows its sentence and needs none here. */
type Translated = Exclude<Locale, 'en'>

/** By the daemon's code. One without a sentence here gets the general one for its status. */
const BY_CODE: Record<Translated, Partial<Record<Code, string>>> = {
  ar: {
    AYLUL_KEY_MISSING: 'مفتاح المزوّد غير موجود.',
    AYLUL_NOT_CONFIGURED: 'AYLUL غير مُعدّ بعد.',
    AYLUL_PROFILE_NOT_FOUND: 'لم يُعثر على الوكيل.',
    AYLUL_PROVIDER_NOT_FOUND: 'لم يُعثر على المزوّد.',
    COMMAND_CONFLICT: 'سبق إرسال طلب مختلف بالمعرّف نفسه.',
    CONTEXT_NOT_CARRIED: 'لا يوجد سياق محفوظ لهذه الخطوة.',
    DECISION_STALE: 'تغيّر هذا القرار بعد أن فتحته. راجعه من جديد.',
    EXTENSION_NAME_CONFLICT: 'هذا الاسم مستخدم من قبل.',
    EXTENSION_NOT_FOUND: 'لم يُعثر على الإضافة.',
    FORK_POINT_NOT_SUPPORTED: 'لا يمكن التفريع إلا من آخر رد مكتمل.',
    HARNESS_LOCKED: 'لا يمكن تغيير الوكيل بعد أن بدأت المحادثة.',
    HARNESS_START_FAILED: 'تعذّر تشغيل الوكيل.',
    HARNESS_UNAVAILABLE: 'هذا الوكيل غير متاح بعد.',
    INVALID_COMMAND: 'لم تقبل خدمة Shadows هذا الطلب.',
    INVALID_DECISION: 'نص القرار فارغ أو أطول من المسموح.',
    INVENTORY_STALE: 'تغيّرت قائمة الملفات أثناء قراءتها. اقرأها من جديد.',
    LANGUAGE_SERVER_UNAVAILABLE: 'تعذّر الحصول على جواب من خادم اللغة في المشروع.',
    MAP_REFUSED: 'لم يُقبل هذا التغيير في خريطة المشروع.',
    MODE_NOT_ALLOWED: 'هذا المشروع لا يسمح بهذا الوضع.',
    ORIGIN_REFUSED: 'لا تقبل خدمة Shadows الطلبات من هذه الصفحة.',
    PATH_ACCESS_DENIED: 'لا صلاحية للوصول إلى هذا المسار.',
    PATH_ALREADY_EXISTS: 'هذا المسار موجود من قبل.',
    PATH_INVALID: 'هذا المسار غير صالح.',
    PATH_NOT_A_DIRECTORY: 'هذا المسار ليس مجلدًا.',
    PATH_NOT_FOUND: 'لم يُعثر على هذا المسار.',
    PATH_UNAVAILABLE: 'تعذّرت قراءة هذا المسار.',
    PERMISSION_NOT_FOUND: 'لم يُعثر على طلب الإذن.',
    PERMISSION_OPTION_NOT_OFFERED: 'هذا الجواب ليس من خيارات طلب الإذن.',
    PERMISSION_SETTLED: 'انتهى طلب الإذن هذا، فلا يقبل جوابًا آخر.',
    PROCESS_SPAWN_FAILED: 'تعذّر تشغيل البرنامج المطلوب.',
    PROCESS_TERMINATION_FAILED: 'تعذّر إيقاف العمل، وقد يكون ما زال يعمل.',
    PROFILE_INVALID: 'إعدادات الوكيل غير صالحة.',
    PROJECT_HAS_THREADS: 'لا يمكن إزالة المشروع لأن فيه محادثات تخطيط.',
    PROTOCOL_UNSUPPORTED: 'هذه النافذة وخدمة Shadows من إصدارين لا يتوافقان. حدّث Shadows.',
    PROVIDER_IN_USE: 'هذا المزوّد مستخدم الآن.',
    QUEUED_MESSAGE_GONE: 'أُرسلت الرسالة المنتظرة أو أُزيلت من قبل.',
    QUEUED_NOTICE_KEPT: 'هذا إشعار من منفِّذ، ولا يُزال من قائمة الانتظار.',
    REVISION_CONFLICT: 'تغيّر المحتوى بعد أن فتحته. راجعه ثم أعد المحاولة.',
    RUNTIME_STOPPING: 'خدمة Shadows تتوقف الآن ولا تقبل عملًا جديدًا.',
    SECRETS_UNAVAILABLE: 'مخزن القيم السرية غير متاح.',
    SECRET_NAME_INVALID: 'اسم متغيّر البيئة غير صالح.',
    SECRET_NAME_RESERVED: 'هذا الاسم محجوز.',
    SECRET_UNREADABLE: 'تعذّر فك تشفير القيمة المحفوظة. استبدلها من الإعدادات.',
    SECRET_VALUE_INVALID: 'قيمة متغيّر البيئة غير صالحة.',
    SETTING_NOT_OFFERED: 'هذا الاختيار غير متاح لهذا الوكيل.',
    SPEECH_NOT_CONFIGURED: 'لم يُعدّ مزوّد للصوت بعد.',
    SPEECH_PROVIDER_FAILED: 'لم يُكمل مزوّد الصوت الطلب.',
    STAGE_BLOCKED: 'مرحلة المشروع الحالية لا تسمح بهذا بعد.',
    STORAGE_UNAVAILABLE: 'تعذّر على خدمة Shadows الوصول إلى بياناتها.',
    THREAD_BUSY: 'المحادثة تعمل الآن. انتظر حتى تنتهي.',
    WORKFLOW_FROZEN_IMMUTABLE: 'هذا الإصدار من الخطة معتمد ولا يتغيّر.',
    WORKFLOW_VALIDATION_FAILED: 'في الخطة ما يجب إصلاحه أولًا.',
  },
}

/** By the code of a run command's refusal, which Core names in lower case. */
const BY_REFUSAL: Record<Translated, Record<string, string>> = {
  ar: {
    agent_answering: 'منفِّذ المهمة يردّ على رسالة الآن.',
    archived: 'الخطة مؤرشفة.',
    bad_scope: 'مسارات الكتابة في المهمة غير صالحة.',
    catalog_unavailable: 'تعذّرت قراءة قائمة المنفِّذين.',
    checks_not_confirmed: 'لم يفحص Shadows هذه المحاولة بعد. لا تُعدّ مكتملة إلا بسبب تكتبه.',
    checks_not_passed: 'لم تنجح كل الفحوص. لا تُعدّ المهمة مكتملة إلا بسبب تكتبه.',
    checks_proved_nothing: 'فحص مرّ ولم يُثبت شيئًا عن هذا العمل. لا تُعدّ المهمة مكتملة إلا بسبب تكتبه.',
    command_conflict: 'سبق إرسال طلب مختلف بالمعرّف نفسه.',
    context_not_recorded: 'بدأت هذه المحاولة قبل أن يحفظ Shadows سياق المحاولات، فلا سياق محفوظ لها.',
    dirty_scope: 'في ملفات هذه المهمة تغييرات لم تُحفظ في git.',
    executor_not_offered: 'إعداد المنفِّذ المختار غير متاح.',
    git_programs_waiting: 'إعدادات Git الخاصة بمجلد المشروع تجعل Git يشغّل برامج لم تقبلها، أو تعذّرت قراءتها، فلم يبدأ شيء. الجواب في صلاحيات المشروع.',
    input_unavailable: 'تعذّر التحقق من ملفات تحتاجها المهمة.',
    lesson_words: 'نص الدرس فارغ أو أطول من المسموح.',
    missing_input: 'ملفات تحتاجها المهمة غير موجودة.',
    no_executor_choice: 'اختر منفِّذًا قبل بدء المهمة.',
    not_found: 'لم يُعثر على المطلوب.',
    not_frozen: 'لا تُشغَّل إلا خطة معتمدة.',
    not_git: 'مجلد المشروع ليس مستودع git.',
    nothing_aside: 'لا ملفات محفوظة جانبًا من هذه المحاولة. لم تترك شيئًا، أو أخذتها محاولة بعدها.',
    overlap: 'مهمة أخرى تحجز ملفات قد تكتب فيها هذه المهمة.',
    saved_clash: 'تعذّرت إعادة ملفات تركتها محاولة سابقة.',
    secrets_unread: 'لم يُحفظ شيء، لأن سرًا محفوظًا لهذا المشروع تعذّرت قراءته. اسمه ظاهر بين أسرار بيئة تشغيل المشروع، وهناك يُستبدل.',
    split_refused: 'لا يمكن تغيير تقسيم المهمة بهذا الشكل.',
    superseded: 'لهذه الخطة إصدار أحدث.',
    task_busy: 'للمهمة محاولة لم يُبتّ فيها بعد.',
    waiting: 'هذه المهمة تنتظر مهمة أخرى قبلها.',
  },
}

/** Which attempt a Start waits for, and why: it says all that Core's own reason does. */
const BY_HELD: Record<Translated, Record<'overlap' | 'task_busy', Record<HeldBy['why'], (task: string) => string>>> = {
  ar: {
    overlap: {
      working: task => `المهمة ${task} تعمل الآن، وقد تكتب في الملفات نفسها.`,
      ending: task => `المهمة ${task} تنتهي الآن، وتبقى ملفاتها محجوزة حتى تنتهي.`,
      unjudged: task => `اكتملت المهمة ${task} وتنتظر المراجعة. تبدأ هذه بعدها، لأنهما قد تكتبان في الملفات نفسها.`,
    },
    task_busy: {
      working: () => 'للمهمة محاولة تعمل الآن.',
      ending: () => 'المحاولة تنتهي الآن وتُحفظ ملفاتها جانبًا.',
      unjudged: () => 'اكتملت محاولة المهمة وتنتظر المراجعة. تبدأ محاولة أخرى بعدها.',
    },
  },
}

/** What is known of a failure that has no sentence of its own: only who answered, and how. */
const GENERAL: Record<Locale, { missing: string; failed: string; refused: string; unexpected: string }> = {
  en: {
    missing: 'What was asked for was not found.', failed: 'The Shadows service answered with an error.',
    refused: 'The Shadows service refused the request.', unexpected: 'Something unexpected went wrong.',
  },
  ar: {
    missing: 'لم يُعثر على المطلوب.', failed: 'ردّت خدمة Shadows بخطأ.',
    refused: 'رفضت خدمة Shadows الطلب.', unexpected: 'حدث خطأ غير متوقع.',
  },
}

const ARABIC = /\p{Script=Arabic}/u

/** A run command is refused with `{ code, reason }`, not the daemon's usual error body. */
function refusalOf(problem: ApiError['problem']): { code: string; reason: string; held: HeldBy | null } | null {
  if (problem.kind !== 'http') return null
  try {
    const body = JSON.parse(problem.body) as Record<string, unknown>
    const { code, reason } = body
    return typeof code === 'string' && typeof reason === 'string' ? { code, reason, held: heldBy(body) } : null
  } catch { return null }
}

/** What Core's refusal of a run says in the page's language; null where Core's own reason is already in it. */
export function refusalSentence(code: string | null, held: HeldBy | null, locale: Locale): string | null {
  if (locale === 'en') return null
  if (held !== null && (code === 'overlap' || code === 'task_busy')) return BY_HELD[locale][code][held.why](taskLabel(held.task))
  return (code === null ? undefined : BY_REFUSAL[locale][code]) ?? GENERAL[locale].refused
}

export interface SaidError {
  /** The sentence in the page's language; null when the original is already in it. */
  sentence: string | null
  code: string | null
  original: string
}

/** A failure as the page says it: its own sentence, with the original kept word for word. */
export function sayError(error: Error, locale: Locale): SaidError {
  if (!(error instanceof ApiError)) {
    const readable = locale === 'en' || ARABIC.test(error.message)
    return { sentence: readable ? null : GENERAL[locale].unexpected, code: null, original: error.message }
  }
  const { problem } = error
  const refusal = refusalOf(problem)
  if (refusal !== null) return { sentence: refusalSentence(refusal.code, refusal.held, locale), code: null, original: refusal.reason }
  if (problem.kind !== 'daemon' && problem.kind !== 'http') return { sentence: null, code: null, original: error.message }
  const { missing, failed, refused } = GENERAL[locale]
  const general = problem.status === 404 ? missing : problem.status >= 500 ? failed : refused
  if (problem.kind === 'http') return { sentence: general, code: null, original: error.message }
  // Core answers a missing thing with the code of an invalid request, so its status says which it is.
  const known = locale === 'en' || (problem.code === 'INVALID_COMMAND' && problem.status === 404)
    ? undefined : BY_CODE[locale][problem.code]
  return { sentence: locale === 'en' ? null : known ?? general, code: problem.code, original: error.message }
}
