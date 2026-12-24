import React from 'react';
import stickerUrl from './laugh-sticker.gif';

/**
 * The sticker's image once it has loaded, and null before that or when it cannot load.
 * It loads as soon as it may be needed: a success lasts only two seconds.
 */
export function useLaughSticker(wanted:boolean):[image:HTMLImageElement|null,failed:()=>void] {
  const [image,setImage]=React.useState<HTMLImageElement|null>(null);
  React.useEffect(()=>{
    if(!wanted)return;
    const next=new Image();
    next.onload=()=>setImage(next);
    next.src=stickerUrl;
    return()=>{next.onload=null;setImage(null);};
  },[wanted]);
  return [image,React.useCallback(()=>setImage(null),[])];
}

const reduced='(prefers-reduced-motion: reduce)';
const isReduced=()=>matchMedia(reduced).matches;
function watchReduced(changed:()=>void):()=>void {
  const query=matchMedia(reduced);
  query.addEventListener('change',changed);
  return()=>query.removeEventListener('change',changed);
}

/**
 * The whole picture as it is, playing unless the person paused motion or asked the system
 * for less of it. Lies over the canvas and takes no pointer, so the canvas button keeps
 * every gesture and its name.
 */
export function LaughSticker({image,paused,onFailure}:{image:HTMLImageElement;paused:boolean;onFailure:()=>void}):React.JSX.Element {
  const animated=!React.useSyncExternalStore(watchReduced,isReduced)&&!paused;
  const still=React.useRef<HTMLCanvasElement>(null);
  React.useLayoutEffect(()=>{
    // An animated image cannot be stopped, but a canvas always takes its first frame.
    still.current?.getContext('2d')?.drawImage(image,0,0);
  },[image,animated]);
  return animated
    ?<img className="aylul-sticker" src={image.src} alt="" decoding="sync" draggable={false} onError={onFailure}/>
    :<canvas className="aylul-sticker" ref={still} width={image.naturalWidth} height={image.naturalHeight} aria-hidden="true"/>;
}
