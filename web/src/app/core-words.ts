// One job: what Core and the things that ship with it say in English only, in the page's language.
//
// English shows Core's own words, so they have one source. Another language goes by the id, or by the
// sentence where Core sends nothing else, and what is not known here stays as it came.

import { useMemo } from 'react'
import type { AddOn } from '@/api/add-ons'
import type { Item } from '@/api/extensions'
import { type Locale, useLocale } from '@/i18n'

type Translated = Exclude<Locale, 'en'>
interface AddOnWords { name?: string; gives: string; settings?: Record<string, string>; secrets?: Record<string, string> }

const ADD_ONS: Record<Translated, Record<string, AddOnWords>> = {
  ar: {
    playwright: {
      name: 'متصفح Playwright', settings: { headless: 'بلا نافذة' },
      gives: 'متصفح يفتحه الوكيل وينقر فيه ويصوّره، ليرى الشاشات التي صنعها ويجرّبها كما يجرّبها أي شخص.',
    },
    'chrome-devtools': {
      settings: { headless: 'بلا نافذة' },
      gives: 'سجل المتصفح والشبكة وقياس الأداء وفحص الصفحات في متصفح Chrome حقيقي، لمعرفة سبب بطء الصفحة أو تعطّلها.',
    },
    shadcn: {
      name: 'مكتبات العناصر الجاهزة',
      gives: 'عناصر React جاهزة من shadcn/ui وMagic UI: يبحث الوكيل فيها ويقرأ شيفرتها ويضيفها، بدل أن يرسم كل عنصر من الصفر.',
    },
    context7: {
      name: 'توثيق المكتبات', gives: 'توثيق حديث وأمثلة لإصدار المكتبة المستخدم نفسه، بدل ما يتذكره النموذج.',
      secrets: { CONTEXT7_API_KEY: 'يعمل بلا مفتاح بحدود أقل. المفتاح المجاني من context7.com/dashboard.' },
    },
    'computer-use': {
      name: 'استخدام الحاسوب', gives: 'الفأرة ولوحة المفاتيح ونوافذ هذا الحاسوب، لبرامج سطح المكتب التي لا طريق آخر إليها.',
    },
    'codebase-memory': {
      name: 'خريطة الشيفرة',
      gives: 'خريطة للشيفرة كلها، من يستدعي من وكيف تتصل الأجزاء، إلى جانب فهرس Shadows نفسه. للمشروع الكبير أو غير المألوف.',
    },
  },
}

/** Only the skills that ship with Shadows: every other description is its own author's. */
const SKILLS: Record<Translated, Record<string, string>> = {
  ar: { 'aylul-hello': 'تشرح مكتبة AYLUL المضمّنة ومفاتيح القدرات لكل وكيل.' },
}

/** Why something cannot be chosen, saved, granted or done, by Core's own sentence. */
const REASONS: Record<Translated, Record<string, string>> = {
  ar: {
    'CLI unavailable': 'برنامج هذا الوكيل غير متاح الآن.',
    'Check the configured CLI and refresh.': 'تحقّق من إعداد برنامج سطر الأوامر ثم حدّث القائمة.',
    'Complete setup in the CLI and refresh.': 'أكمل الإعداد في برنامج سطر الأوامر ثم حدّث القائمة.',
    'The CLI timed out. Refresh to retry.': 'انتهت مهلة استجابة برنامج سطر الأوامر. حدّث القائمة للمحاولة مجددًا.',
    'The CLI returned an invalid or oversized catalog.': 'أعاد برنامج سطر الأوامر قائمة غير صالحة أو أكبر من الحد المسموح.',
    'This catalog is not supported by the configured CLI.': 'برنامج سطر الأوامر المحدّد لا يدعم هذه القائمة.',
    'Coming later': 'سيأتي لاحقًا.',
    'Start Shadows with --codex and --codex-home to use Codex': 'لاستخدام Codex شغّل Shadows مع \u2066--codex\u2069 و\u2066--codex-home\u2069.',
    'Ask the Planner for a fresh offer.': 'اطلب من المخطِّط عرضًا جديدًا.',
    'The plan changed after this offer. Ask the Planner for a fresh offer.': 'تغيّرت الخطة بعد هذا العرض. اطلب من المخطِّط عرضًا جديدًا.',
    'Base URL must match the preset.': 'يجب أن يطابق العنوان عنوان الإعداد المختار.',
    'Context window must be from 1000 to 10000000.': 'نافذة السياق من 1000 إلى 10000000.',
    'Each model is listed once.': 'يُذكر كل نموذج مرة واحدة.',
    'Label must be at most 64 characters.': 'التسمية 64 حرفًا على الأكثر.',
    'Label must not contain control characters.': 'في التسمية رموز غير مقبولة.',
    'Model ids must be 1 to 128 printable characters with no spaces.': 'معرّف النموذج من 1 إلى 128 حرفًا بلا مسافات.',
    'Models must be 1 to 20 ids.': 'اختر من نموذج واحد إلى 20 نموذجًا.',
    'Name must be 1 to 256 bytes.': 'الاسم فارغ أو أطول من المسموح.',
    'Name must match the preset.': 'يجب أن يطابق الاسم اسم الإعداد المختار.',
    "Managed by the project's Claude Code settings.": 'تضبطه إعدادات Claude Code في المشروع.',
    'Plugin servers stay off. Only skills are granted.': 'خوادم الإضافات تبقى مطفأة. لا تُمنح إلا المهارات.',
    'Install this plugin before granting access.': 'ثبّت هذه الإضافة قبل منح الوصول إليها.',
    'This plugin has no skills to grant.': 'لا مهارات في هذه الإضافة لمنحها.',
    'This package has no verified skill delivery for this scope.': 'لم يثبت أن مهارات هذه الحزمة تصل إلى الوكلاء من هنا.',
    'Approved for an earlier revision. Review it again.': 'سُمح بإصدار أقدم. راجعه من جديد.',
    'Grant the plugin before choosing its skills.': 'امنح الإضافة قبل اختيار مهاراتها.',
    'The installed inventory is unavailable.': 'تعذّرت قراءة ما هو مثبّت.',
    'The installed inventory is unavailable. Saved decisions stay revocable.': 'تعذّرت قراءة ما هو مثبّت. ما سُمح به من قبل يمكن سحبه.',
    'Native changes affect the provider profile outside Shadows.': 'هذه التغييرات تمس إعدادات البرنامج نفسه خارج Shadows.',
    'Component inventory could not be verified.': 'تعذّر التحقق من المكوّنات.',
    'Could not confirm the change. Check installed state.': 'تعذّر التأكد من التغيير. تحقّق مما هو مثبّت.',
    'Plugins are disabled for the managed Codex designer.': 'الإضافات معطّلة لمصمّم Codex الذي يديره Shadows.',
    "That task does not build this Screen's latest revision.": 'هذه المهمة لا تبني أحدث نسخة من هذه الشاشة.',
  },
}

/** One sentence of Core's, and what it says here of the names in it. */
export type CoreSentence = readonly [RegExp, (name: (group: string) => string) => string]

/** What the first of `sentences` that `text` is says; `null` when it is none of them. A name keeps its
 * own direction inside the sentence, and one that is not there is empty. */
export function sayOf(sentences: readonly CoreSentence[], text: string): string | null {
  for (const [sentence, say] of sentences) {
    const names = sentence.exec(text)
    if (names !== null) return say(group => names.groups?.[group] === undefined ? '' : `\u2068${names.groups[group]}\u2069`)
  }
  return null
}

/** The one voice provider whose name is a description. */
const provider = (name: (group: string) => string) => name('provider').includes('Local server') ? 'الخادم المحلي' : name('provider')
/** What a voice provider did, or how its test ended (core-speech). */
const SPEECH: Record<Translated, readonly CoreSentence[]> = {
  ar: [
    [/^Could not reach the speech provider\.$/, () => 'تعذّر الوصول إلى مزوّد الصوت.'],
    [/^The speech provider returned an unexpected response\.$/, () => 'ردّ مزوّد الصوت بجواب غير مفهوم.'],
    [/^The server answers\.$/, () => 'الخادم يجيب.'],
    [/^(?<provider>.+) answers\.$/, name => `${provider(name)} يجيب.`],
    [/^(?<provider>.+) refused the key\.$/, name => `رفض ${provider(name)} المفتاح.`],
    [/^(?<provider>.+) does not know this address, model or voice\.$/, name => `لا يعرف ${provider(name)} هذا العنوان أو النموذج أو الصوت.`],
    [/^(?<provider>.+) says the usage limit is reached\. Try again shortly\.$/, name => `وصلت إلى حد الاستخدام لدى ${provider(name)}. أعد المحاولة بعد قليل.`],
    [/^(?<provider>.+) answered with error (?<code>-?\d+)\.$/, name => `ردّ ${provider(name)} بخطأ ${name('code')}.`],
  ],
}

/** How a recheck somebody asked for ended with no failure (core-runs). */
const RECHECK: Record<Translated, readonly CoreSentence[]> = {
  ar: [[
    /^\[Shadows\] As (?:(?<person>the person)|you) asked, Shadows reran the checks of the project's done tasks\. (?:(?<all>Every check passed)|No check failed)\.(?: The contract check of (?<skipped>\d+) task\(s\) could not run\.)?(?: These ended well and ran no test: (?<idle>.+)\.)?$/,
    name => [
      `أعاد Shadows فحوص المهام المنجزة في المشروع بطلب ${name('person') === '' ? 'من المخطِّط' : 'منك'}.`,
      name('all') === '' ? 'لم يفشل أي فحص.' : 'نجحت كل الفحوص.',
      name('skipped') === '' ? '' : `مهام تعذّر التحقق من ملفاتها ودوالها الموعودة: ${name('skipped')}.`,
      name('idle') === '' ? '' : `هذه انتهت بنجاح ولم تشغّل أي اختبار: ${name('idle')}.`,
    ].filter(part => part !== '').join(' '),
  ]],
}

const of = <T>(words: Record<string, T>, id: string): T | undefined => Object.hasOwn(words, id) ? words[id] : undefined

export function coreWords(locale: Locale) {
  return {
    addOn: (addOn: AddOn): AddOn => {
      const words = locale === 'en' ? undefined : of(ADD_ONS[locale], addOn.id)
      return words === undefined ? addOn : {
        ...addOn, name: words.name ?? addOn.name, gives: words.gives,
        settings: addOn.settings.map(setting => ({ ...setting, label: words.settings?.[setting.id] ?? setting.label })),
        secrets: addOn.secrets.map(secret => ({ ...secret, about: words.secrets?.[secret.name] ?? secret.about })),
      }
    },
    /** What a skill or a server of the library does. */
    about: (item: Pick<Item, 'name' | 'description' | 'bundled'>): string =>
      (locale === 'en' || item.bundled !== true ? undefined : of(SKILLS[locale], item.name)) ?? item.description,
    why: (reason: string): string => (locale === 'en' ? undefined : of(REASONS[locale], reason)) ?? reason,
    /** `null` for a sentence the voice providers are not known to end with. */
    speech: (sentence: string): string | null => locale === 'en' ? sentence : sayOf(SPEECH[locale], sentence),
    recheck: (sentence: string): string => (locale === 'en' ? null : sayOf(RECHECK[locale], sentence)) ?? sentence,
  }
}

export function useCoreWords(): ReturnType<typeof coreWords> {
  const { locale } = useLocale()
  return useMemo(() => coreWords(locale), [locale])
}
