import {readFileSync} from 'node:fs';
import {test,expect,type Page} from '@playwright/test';
import {FAILURE_STATUSES} from '../../src/features/companion/automatic.ts';
import {PERSONAS,PERSONA_KEY,SUCCESS_FACES,SUCCESS_KEY} from '../../src/features/companion/persona.ts';
import {installComposerNative} from './fakes.ts';

test.beforeEach(async({page})=>{
  await page.setViewportSize({width:240,height:240});
  await page.addInitScript(()=>{
    // One particle layout, so that two page loads of the same still compare equal.
    Math.random=()=>0.5;
    Object.assign(window,{draws:0});
    const clear=CanvasRenderingContext2D.prototype.clearRect;
    CanvasRenderingContext2D.prototype.clearRect=function(...args){(window as any).draws++;return clear.apply(this,args);};
    // Chrome moves a canvas that is read back from the GPU to software, and the two rasterize
    // edges differently. Software from the start lets two drawings be compared exactly.
    const context=HTMLCanvasElement.prototype.getContext as any;
    HTMLCanvasElement.prototype.getContext=function(this:HTMLCanvasElement,kind:string,options?:object){return context.call(this,kind,{...options,willReadFrequently:true});} as any;
  });
  await page.addInitScript(installComposerNative);
});

/** What the character's own canvas shows; a resting sticker is a second canvas above it. */
const picture=(page:Page)=>page.locator('.aylul-poke canvas').evaluate((canvas:HTMLCanvasElement)=>canvas.toDataURL());
async function image(page:Page){
  await expect.poll(()=>page.evaluate(()=>(window as any).draws)).toBeGreaterThan(0);
  return picture(page);
}
const store=(page:Page,value:string,key=PERSONA_KEY)=>page.evaluate(([key,value])=>localStorage.setItem(key,value),[key,value]);
const commands=(page:Page)=>page.evaluate(()=>(window as any).__composerFx.calls.map((call:{command:string})=>call.command));

test('the stored character survives a reload and an unknown one draws AYLUL',async({page})=>{
  test.slow();
  await page.emulateMedia({reducedMotion:'reduce'});
  await page.goto('/companion.html');
  const aylul=await image(page);
  const drawn:Record<string,string>={};
  for(const id of ['laughing','fuming','aylul','someone-else']){
    await store(page,id);
    await page.reload();
    drawn[id]=await image(page);
  }
  expect(drawn.laughing).not.toBe(aylul);
  expect(drawn.fuming).not.toBe(aylul);
  expect(drawn.fuming).not.toBe(drawn.laughing);
  expect(drawn.aylul).toBe(aylul);
  expect(drawn['someone-else']).toBe(aylul);
});

test('refused storage still draws AYLUL',async({page})=>{
  await page.emulateMedia({reducedMotion:'reduce'});
  await page.goto('/companion.html');
  const aylul=await image(page);
  await page.addInitScript(()=>{Object.defineProperty(window,'localStorage',{get(){throw new DOMException('refused','SecurityError');}});});
  await page.reload();
  expect(await image(page)).toBe(aylul);
  await expect(page.getByRole('alert')).toHaveCount(0);
});

test('a choice made in another window repaints the open companion',async({page,context})=>{
  await page.emulateMedia({reducedMotion:'reduce'});
  await page.goto('/companion.html');
  const aylul=await image(page);
  const settings=await context.newPage();
  await settings.goto('/tests/companion/fixture.html');
  const now=()=>page.locator('canvas').evaluate((canvas:HTMLCanvasElement)=>canvas.toDataURL());
  await store(settings,'laughing');
  await expect.poll(now).not.toBe(aylul);
  const laughing=await now();
  await store(settings,'fuming');
  await expect.poll(now).not.toBe(laughing);
  await settings.evaluate(()=>localStorage.clear());
  await expect.poll(now).toBe(aylul);
  expect((await commands(page)).filter((command:string)=>command==='companion_ready')).toHaveLength(1);
});

test('a paused companion shows the new character once without moving',async({page})=>{
  await page.goto('/companion.html');
  await image(page);
  await page.clock.install();
  await page.evaluate(()=>(window as any).__composerFx.publish({paused:true}));
  await page.clock.runFor(100);
  const draws=()=>page.evaluate(()=>(window as any).draws);
  for(const id of ['laughing','fuming']){
    const before=await image(page),count=await draws();
    await page.clock.runFor(1000);
    expect(await draws()).toBe(count);
    await page.evaluate(([key,value])=>{
      localStorage.setItem(key,value);
      window.dispatchEvent(new StorageEvent('storage',{key,newValue:value}));
    },[PERSONA_KEY,id]);
    await page.clock.runFor(100);
    const after=await image(page);
    expect(after).not.toBe(before);
    await page.clock.runFor(1000);
    expect(await image(page)).toBe(after);
  }
  // Resuming moves the character that was chosen while paused.
  const still=await image(page);
  await page.evaluate(()=>(window as any).__composerFx.publish({paused:false}));
  await page.clock.runFor(500);
  expect(await image(page)).not.toBe(still);
});

for(const id of ['laughing','fuming','sticker'])test(`${id} keeps the drag, panel and chat gestures`,async({page})=>{
  await page.addInitScript(([key,value])=>localStorage.setItem(key,value),[PERSONA_KEY,id]);
  await page.goto('/companion.html');
  await image(page);
  if(id==='sticker')await expect(page.locator('img.aylul-sticker')).toBeVisible();
  await expect(page.getByRole('button',{name:'Open AYLUL panel or drag AYLUL'})).toBeVisible();
  await page.mouse.move(120,120);await page.mouse.down();await page.mouse.move(150,120);await page.mouse.up();
  await expect.poll(()=>commands(page)).toContain('drag_companion');
  expect(await commands(page)).not.toContain('companion_panel');
  await page.getByRole('button',{name:'Talk to AYLUL'}).click();
  await expect(page.getByRole('textbox')).toBeVisible();
  await page.mouse.click(120,120);
  await expect.poll(()=>commands(page)).toContain('companion_panel');
});

/** Picks a character the way another window does, without a reload. */
const pick=(page:Page,value:string)=>page.evaluate(([key,value])=>{
  localStorage.setItem(key,value);
  window.dispatchEvent(new StorageEvent('storage',{key,newValue:value}));
},[PERSONA_KEY,value]);
const present=(page:Page,expression:string,status:string)=>page.evaluate(([expression,status])=>
  (window as any).__composerFx.publish({presence:{expression,status,preview:null}}),[expression,status]);
/** A still canvas repaints once per change; five frames without a repaint mean it is done. */
const settled=(page:Page)=>page.evaluate(async()=>{
  for(let last=-1,same=0;same<5;){
    await new Promise(resolve=>requestAnimationFrame(resolve));
    const {draws}=window as any;
    same=draws===last?same+1:0;last=draws;
  }
});
const NO_CORE='Core unavailable. Retry local Core in Settings.';

test('Automatic laughs at a finished reply, fumes at a failure and is AYLUL otherwise',async({page})=>{
  test.slow();
  await page.emulateMedia({reducedMotion:'reduce'});
  await page.goto('/companion.html');
  await image(page);
  // The states of one session in the order native sends them.
  const states:[expression:string,status:string,face:string][]=[
    ['idle','Choose an agent','aylul'],
    ['blocked','Connecting','aylul'],
    ['idle','Ready','aylul'],
    ['thinking','Thinking','aylul'],
    ['working','Working','aylul'],
    ['blocked','Waiting for you','aylul'],
    ['speaking','Replying','aylul'],
    ['success','Reply ready','laughing'],
    ['idle','Ready','aylul'],
    ['thinking','Thinking','aylul'],
    ['blocked','Turn failed. Open the conversation.','fuming'],
    ['thinking','Thinking','aylul'],
    ['blocked','Turn interrupted. Open the conversation.','fuming'],
    ['blocked','Reconnecting','aylul'],
    ['blocked','Unavailable. Retry local Core in Settings.','fuming'],
    ['blocked','Connecting','aylul'],
    ['blocked','Add a provider key in Settings.','aylul'],
    ['blocked','Agent unavailable. Choose an agent.','fuming'],
    ['idle','Stopped','aylul'],
    ['blocked','A status this window has never heard of','aylul'],
  ];
  // What each face looks like in each state, picked by hand: the ring still follows the state.
  const faces:Record<string,Record<string,string>>={};
  for(const [expression,status] of states){
    if(faces[status])continue;
    await present(page,expression,status);
    faces[status]={};
    for(const id of ['aylul','laughing','fuming']){
      await pick(page,id);
      await settled(page);
      faces[status][id]=await picture(page);
    }
    expect(new Set(Object.values(faces[status])).size,status).toBe(3);
  }
  const before=await commands(page);
  await pick(page,'automatic');
  for(const [expression,status,face] of states){
    await present(page,expression,status);
    await expect(page.getByRole('status',{name:'AYLUL status'})).toHaveText(status);
    await settled(page);
    const shown=await picture(page);
    expect(Object.keys(faces[status]).find(id=>faces[status][id]===shown),status).toBe(face);
  }
  // It is drawn from the state native already sends.
  expect(await commands(page)).toEqual(before);
});

test('Automatic waits for a starting Core before it fumes',async({page})=>{
  await page.emulateMedia({reducedMotion:'reduce'});
  await page.goto('/companion.html');
  await image(page);
  await page.clock.install();
  // React renders between the two runs, and the second one paints what it rendered.
  const draw=async()=>{await page.clock.runFor(100);await page.clock.runFor(100);return picture(page);};
  const by=async(id:string)=>{await pick(page,id);return draw();};
  await present(page,'blocked',NO_CORE);
  const aylul=await by('aylul'),fuming=await by('fuming');
  expect(fuming).not.toBe(aylul);
  // Connected in time: this was only a start.
  await present(page,'blocked','Connecting');
  await by('automatic');
  await present(page,'blocked',NO_CORE);
  await page.clock.runFor(29_000);
  expect(await draw()).toBe(aylul);
  await present(page,'idle','Ready');
  await page.clock.runFor(29_000);
  // Never connected. Hearing the same state again does not start the wait over.
  await present(page,'blocked',NO_CORE);
  await page.clock.runFor(20_000);
  await present(page,'blocked',NO_CORE);
  await page.clock.runFor(14_000);
  expect(await draw()).toBe(aylul);
  await page.clock.runFor(1_000);
  expect(await draw()).toBe(fuming);
  await present(page,'blocked','Connecting');
  expect(await draw()).toBe(aylul);
});

test('Automatic survives a reload and stays still while paused; a character picked by hand ignores the outcome',async({page})=>{
  const failed='Turn failed. Open the conversation.';
  await page.goto('/companion.html');
  await store(page,'automatic');
  await page.reload();
  await image(page);
  await page.clock.install();
  await page.evaluate(()=>(window as any).__composerFx.publish({paused:true}));
  await page.clock.runFor(200);
  const calm=await picture(page);
  await present(page,'blocked',failed);
  await page.clock.runFor(200);
  const angry=await picture(page);
  expect(angry).not.toBe(calm);
  await page.clock.runFor(2_000);
  expect(await picture(page)).toBe(angry);
  const by=async(id:string)=>{await pick(page,id);await page.clock.runFor(200);return picture(page);};
  expect(await by('fuming')).toBe(angry);
  // Neither AYLUL nor Laughing turns angry when picked by hand.
  expect(await by('aylul')).not.toBe(angry);
  const laughing=await by('laughing');
  expect(laughing).not.toBe(angry);
  await present(page,'blocked','Waiting for you');
  await page.clock.runFor(200);
  expect(await picture(page)).toBe(laughing);
});

const STICKER_FILE='/src/features/companion/laugh-sticker.gif';
/** How far the resting sticker is from one frame of the file, as decoded apart from the page: mean difference per channel. */
const fromFrame=(page:Page,frameIndex:number)=>page.evaluate(async([file,frameIndex])=>{
  const still=document.querySelector<HTMLCanvasElement>('canvas.aylul-sticker')!,{width,height}=still;
  const data=await (await fetch(file as string)).arrayBuffer();
  const {image}=await new (window as any).ImageDecoder({data,type:'image/gif'}).decode({frameIndex});
  const context=new OffscreenCanvas(width,height).getContext('2d')!;
  context.drawImage(image,0,0);
  const frame=context.getImageData(0,0,width,height).data,shown=still.getContext('2d')!.getImageData(0,0,width,height).data;
  let sum=0;
  for(let i=0;i<frame.length;i++)sum+=Math.abs(frame[i]-shown[i]);
  return sum/frame.length;
},[STICKER_FILE,frameIndex]);

test('the laugh sticker is the whole square file, unframed and alone, and rests only for pause or reduced motion',async({page})=>{
  await page.goto('/companion.html');
  await image(page);
  await store(page,'sticker');
  await page.reload();
  const playing=page.locator('img.aylul-sticker'),resting=page.locator('canvas.aylul-sticker');
  await expect(playing).toBeVisible();
  expect(await playing.evaluate((img:HTMLImageElement)=>[new URL(img.src).pathname,img.naturalWidth])).toEqual([STICKER_FILE,200]);
  // Square, in the middle, between the reply bubble and the status line.
  const box=(await playing.boundingBox())!;
  expect(box.width).toBe(box.height);
  expect(box.x+box.width/2).toBe(120);
  expect(box.y).toBeGreaterThanOrEqual(56);
  expect(box.y+box.height).toBeLessThanOrEqual(213);
  const look=(sticker:typeof playing)=>sticker.evaluate(element=>{
    const {objectFit,borderRadius,borderWidth,boxShadow,clipPath,maskImage,filter}=getComputedStyle(element);
    return {objectFit,borderRadius,borderWidth,boxShadow,clipPath,maskImage,filter};
  });
  const bare={objectFit:'contain',borderRadius:'0px',borderWidth:'0px',boxShadow:'none',clipPath:'none',maskImage:'none',filter:'none'};
  expect(await look(playing)).toEqual(bare);
  // The canvas below stays for the gestures and shows nothing: no ring, shadow or dust.
  const drawn=()=>page.locator('.aylul-poke canvas').evaluate((canvas:HTMLCanvasElement)=>
    canvas.getContext('2d')!.getImageData(0,0,canvas.width,canvas.height).data.some(value=>value>0));
  expect(await drawn()).toBe(false);
  const moves=async(why:string)=>{
    const first=await playing.screenshot();
    await expect.poll(async()=>(await playing.screenshot()).equals(first),why).toBe(false);
  };
  await moves('playing');
  const publish=(change:object)=>page.evaluate(change=>(window as any).__composerFx.publish(change),change);
  const rests:Record<string,[stop:()=>Promise<void>,go:()=>Promise<void>]>={
    paused:[()=>publish({paused:true}),()=>publish({paused:false})],
    'reduced motion':[()=>page.emulateMedia({reducedMotion:'reduce'}),()=>page.emulateMedia({reducedMotion:'no-preference'})],
  };
  for(const [why,[stop,go]] of Object.entries(rests)){
    await stop();
    await expect(resting,why).toHaveCount(1);
    await expect(playing,why).toHaveCount(0);
    expect(await fromFrame(page,0),why).toBeLessThan(1);
    expect(await fromFrame(page,40),why).toBeGreaterThan(5);
    expect(await look(resting),why).toEqual(bare);
    expect(await resting.boundingBox(),why).toEqual(box);
    await go();
    await expect(playing,why).toBeVisible();
    await expect(resting,why).toHaveCount(0);
    await moves(why);
  }
  // Another character gets its ring back.
  await pick(page,'fuming');
  await expect.poll(drawn).toBe(true);
  expect((await commands(page)).filter((command:string)=>command==='companion_ready')).toHaveLength(1);
});

test('Automatic celebrates with the chosen face, which another window can change meanwhile',async({page,context})=>{
  await page.emulateMedia({reducedMotion:'reduce'});
  await page.goto('/companion.html');
  await image(page);
  const sticker=page.locator('.aylul-sticker');
  await present(page,'success','Reply ready');
  await pick(page,'laughing');
  await settled(page);
  const laughing=await picture(page);
  // A choice made before the sticker existed goes on laughing as it did.
  await pick(page,'automatic');
  await settled(page);
  expect(await picture(page)).toBe(laughing);
  const settings=await context.newPage();
  await settings.goto('/tests/companion/fixture.html');
  await store(settings,'sticker',SUCCESS_KEY);
  await expect(sticker).toBeVisible();
  for(const [expression,status] of [['idle','Ready'],['thinking','Thinking'],['blocked','Waiting for you'],['blocked','Turn failed. Open the conversation.']]){
    await present(page,expression,status);
    await expect(sticker,status).toHaveCount(0);
  }
  await present(page,'success','Reply ready');
  await expect(sticker).toBeVisible();
  // An unknown choice is Laughing.
  await store(settings,'someone-else',SUCCESS_KEY);
  await expect(sticker).toHaveCount(0);
  await settled(page);
  expect(await picture(page)).toBe(laughing);
  // It belongs to Automatic alone.
  await store(settings,'sticker',SUCCESS_KEY);
  await expect(sticker).toBeVisible();
  await store(settings,'fuming');
  await expect(sticker).toHaveCount(0);
});

test('a sticker that cannot load leaves Laughing in its place',async({page})=>{
  let refused=0;
  await page.route('**/laugh-sticker.gif',route=>{refused++;return route.abort();});
  await page.emulateMedia({reducedMotion:'reduce'});
  await page.goto('/companion.html');
  await image(page);
  await present(page,'success','Reply ready');
  await pick(page,'laughing');
  await settled(page);
  const laughing=await picture(page);
  await store(page,'sticker',SUCCESS_KEY);
  for(const id of ['sticker','automatic']){
    const before=refused;
    await pick(page,'aylul');
    await pick(page,id);
    await expect.poll(()=>refused).toBeGreaterThan(before);
    await settled(page);
    expect(await picture(page),id).toBe(laughing);
    await expect(page.locator('.aylul-sticker')).toHaveCount(0);
  }
  await expect(page.getByRole('alert')).toHaveCount(0);
});

test('every failure Automatic knows is a text native still sends',()=>{
  // Matched by text across two languages: a reworded status would silently stop the anger.
  const native=['projection.rs','watcher.rs','core_client/observer.rs'].map(file=>
    readFileSync(new URL(`../../src-tauri/src/presence/${file}`,import.meta.url),'utf8')).join('\n');
  for(const status of FAILURE_STATUSES)expect(native).toContain(`"${status}"`);
});

test('each face moves, repeats exactly and is never cut by the window',async({page})=>{
  await page.goto('/tests/companion/fixture.html');
  const results=await page.evaluate(async()=>{
    const source='/src/features/companion/';
    const {renderScene}=await import(/* @vite-ignore */ source+'renderer/index.ts');
    const {createMotion,advanceMotion,readFrame}=await import(/* @vite-ignore */ source+'animation/index.ts');
    const {DEFAULT_SETTINGS}=await import(/* @vite-ignore */ source+'catalog.ts');
    const size=240,viewport={width:size,height:size,dpr:1};
    const canvas=document.createElement('canvas');canvas.width=canvas.height=size;
    const context=canvas.getContext('2d',{willReadFrequently:true})!;
    const out:Record<string,{moves:boolean;repeats:boolean;cut:number}>={};
    for(const persona of ['laughing','fuming']){
      let cut=0,moves=true,repeats=true;
      for(const pointer of [null,{x:0,y:0},{x:size,y:size}]){
        const seen=new Set<string>();
        const input={persona,viewport,settings:DEFAULT_SETTINGS,outfit:'default',scene:'studio',pointer,direction:null,perch:null,
          presentation:{expression:'idle',statusText:'',message:null}};
        const motion=createMotion(viewport,()=>0.5);
        const draw=()=>{context.clearRect(0,0,size,size);renderScene(context,readFrame(motion,input),DEFAULT_SETTINGS);return canvas.toDataURL();};
        for(let step=0;step<120;step++){
          const first=draw();
          if(step%40===0){seen.add(first);repeats&&=draw()===first;}
          const pixels=context.getImageData(0,0,size,size).data;
          for(let i=0;i<size;i++)for(const [x,y] of [[i,0],[i,size-1],[0,i],[size-1,i]])cut=Math.max(cut,pixels[(y*size+x)*4+3]);
          advanceMotion(motion,0.05,input);
        }
        moves&&=seen.size===3;
      }
      out[persona]={moves,repeats,cut};
    }
    return out;
  });
  for(const id of ['laughing','fuming'])expect(results[id],id).toEqual({moves:true,repeats:true,cut:0});
});

test('the settings page offers the characters this window can draw, under the same key',()=>{
  // Two workspaces with no shared source: a mismatch would silently stop the choice from arriving.
  const settings=readFileSync(new URL('../../../../web/src/app/desktop/companion-controls.tsx',import.meta.url),'utf8');
  const ids=(list:string)=>{
    const text=settings.split(`const ${list}=[`)[1].split('] as const')[0];
    return [...text.matchAll(/\{id:'([a-z]+)',label:/g)].map(match=>match[1]);
  };
  expect(settings).toContain(`const personaKey='${PERSONA_KEY}'`);
  expect(ids('personas')).toEqual([...PERSONAS]);
  expect(settings).toContain(`const successKey='${SUCCESS_KEY}'`);
  expect(ids('successFaces')).toEqual([...SUCCESS_FACES]);
});
