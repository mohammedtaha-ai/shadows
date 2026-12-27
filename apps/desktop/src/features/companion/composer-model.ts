// Unsent text and command identity belong to one native conversation scope.
import {named,text} from '../../platform/language.ts';
export type Attempt={scope:string;text:string;commandId:string};
export function createDrafts(){
 const values=new Map<string,string>();
 return {read:(scope:string)=>values.get(scope)??'',write:(scope:string,text:string)=>{values.set(scope,text);},drop:(keep:string|null)=>{for(const scope of values.keys())if(scope!==keep)values.delete(scope);}};
}
export function nextAttempt(previous:Attempt|null,scope:string,text:string,newId:()=>string):Attempt{
 return previous?.scope===scope&&previous.text===text?previous:{scope,text,commandId:newId()};
}
export function submitKey(event:{key:string;shiftKey:boolean;isComposing:boolean}):'send'|'newline'|'close'|null{
 if(event.key==='Escape')return 'close';
 if(event.key!=='Enter'||event.isComposing)return null;
 return event.shiftKey?'newline':'send';
}
export function errorMessage(code:string):string{
 return named('send',code,text('send.failed'));
}
