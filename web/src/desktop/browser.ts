import {listen} from '@tauri-apps/api/event'
import {nativeCall} from './native'

export interface BrowserTab {id:number;url:string;title:string;loading:boolean;canGoBack:boolean;canGoForward:boolean}
export interface BrowserView {
  revision:number
  tabs:BrowserTab[]
  active:number|null
  /** `shared`: the agent drives these pages. `own`: this system's web view cannot be driven, so it keeps its own. */
  agent:'shared'|'off'|'own'
  notice:'download'|null
}
/** Where the page goes in the window, in CSS pixels; null takes every page off the screen. */
export interface BrowserPlace {x:number;y:number;width:number;height:number;zoom:number;visible:boolean}
/** `png` is base64. */
export interface BrowserPicture {url:string;title:string;png:string}
/** One mark on a page. `comment` is the person's; the rest is the page's word for what it is on. */
export interface PageMark {
  id:number
  kind:'element'|'pencil'|'rectangle'|'text'
  comment:string
  selector:string;tag:string;role:string;name:string;words:string
  /** Whether its element is in the page now, where, and whether that is on screen. */
  found:boolean;seen:boolean
  area:{x:number;y:number;width:number;height:number}|null
  component:{names:string[];source:string;used:string}|null
}
export interface PageMarked {
  tab:number;url:string;title:string;on:boolean;marks:PageMark[]
  /** The person pressed Send, or the shortcut, in the page. */
  send:boolean;toggle:boolean
}
export type MarkChange={kind:'leave'|'clear'}|{kind:'remove'|'edit';id:number}

export const browser={
  open:(url:string)=>nativeCall<BrowserView>('browser_open',{url}),
  state:()=>nativeCall<BrowserView>('browser_state'),
  navigate:(tab:number,url:string)=>nativeCall<void>('browser_navigate',{tab,url}),
  act:(tab:number,act:'show'|'back'|'forward'|'reload'|'stop'|'close')=>nativeCall<void>('browser_act',{tab,act}),
  place:(place:BrowserPlace|null)=>nativeCall<void>('browser_place',{place}),
  picture:(tab:number)=>nativeCall<BrowserPicture>('browser_picture',{tab}),
  mark:(tab:number,theme:Record<string,string>,next:number)=>nativeCall<void>('browser_mark',{tab,theme,next}),
  changeMarks:(tab:number,change:MarkChange)=>nativeCall<void>('browser_mark_change',{tab,change}),
  /** `last`: without the toolbar, the one that is sent. */
  markPicture:(tab:number,last:boolean)=>nativeCall<BrowserPicture>('browser_mark_picture',{tab,last}),
  listenMarks:(receive:(marked:PageMarked)=>void)=>listen<PageMarked>('browser-marks',event=>receive(event.payload)),
  listen:(receive:(view:BrowserView)=>void)=>listen<BrowserView>('browser',event=>receive(event.payload)),
}
