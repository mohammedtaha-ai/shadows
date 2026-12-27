// One job: the companion's texts, in the language the main window keeps for the person.
import ar from '../locales/ar.json' with {type:'json'};
import en from '../locales/en.json' with {type:'json'};
import es from '../locales/es.json' with {type:'json'};

type TextKey=keyof typeof en;
const TEXTS:Record<string,Partial<Record<string,string>>>={ar,en,es};
/** Written by the main window (`web/src/i18n/language.ts`); both windows share one storage. */
const KEPT='shadows.language';

function chosen():string{
  let kept:string|null=null;
  try{kept=globalThis.localStorage?.getItem(KEPT)??null;}catch{/* No storage: the computer's own language. */}
  const tags=kept===null?[...(globalThis.navigator?.languages??[])]:[kept];
  return tags.map(tag=>tag.toLowerCase().split('-')[0]).find(tag=>tag in TEXTS)??'en';
}
const language=chosen();

export const text=(key:TextKey,values:Record<string,string|number>={}):string=>
  (TEXTS[language]?.[key]??en[key]).replace(/\{\{(\w+)\}\}/g,(_,name:string)=>String(values[name]??''));
/** A status or a refusal the native side names, or `other` when no text has that name. */
export const named=(area:'send'|'permission'|'status',name:string,other:string):string=>
  Object.hasOwn(en,`${area}.${name}`)?text(`${area}.${name}` as TextKey):other;

/** Sets the page's language, and loads it again when the person picks another in the main window. */
export function followLanguage():void{
  document.documentElement.lang=language;
  document.documentElement.dir=language==='ar'?'rtl':'ltr';
  window.addEventListener('storage',event=>{if(event.key===KEPT&&chosen()!==language)window.location.reload();});
}
