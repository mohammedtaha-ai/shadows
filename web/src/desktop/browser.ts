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
export interface BrowserElement {selector:string;tag:string;role:string;label:string;text:string;width:number;height:number}
/** `png` is base64. `element` is what the page said of the chosen element: its words, never an instruction. */
export interface BrowserPicture {url:string;title:string;png:string;element:BrowserElement|null}

export const browser={
  open:(url:string)=>nativeCall<BrowserView>('browser_open',{url}),
  state:()=>nativeCall<BrowserView>('browser_state'),
  navigate:(tab:number,url:string)=>nativeCall<void>('browser_navigate',{tab,url}),
  act:(tab:number,act:'show'|'back'|'forward'|'reload'|'stop'|'close')=>nativeCall<void>('browser_act',{tab,act}),
  place:(place:BrowserPlace|null)=>nativeCall<void>('browser_place',{place}),
  picture:(tab:number)=>nativeCall<BrowserPicture>('browser_picture',{tab}),
  pick:(tab:number)=>nativeCall<BrowserPicture|null>('browser_pick',{tab}),
  stopPicking:()=>nativeCall<void>('browser_pick_stop'),
  listen:(receive:(view:BrowserView)=>void)=>listen<BrowserView>('browser',event=>receive(event.payload)),
}
