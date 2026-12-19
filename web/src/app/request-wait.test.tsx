// @vitest-environment happy-dom
import {act} from 'react'
import {createRoot} from 'react-dom/client'
import {expect,it,vi} from 'vitest'
import {RequestWait} from './request-wait'

it('one waiting hint per request',()=>{
  vi.useFakeTimers()
  const host=document.createElement('div')
  const root=createRoot(host)
  const render=(key:string,pending=true)=>act(()=>root.render(<RequestWait pending={pending} requestKey={key}/>))
  try{
    render('first')
    act(()=>{vi.advanceTimersByTime(9999)})
    expect(host.textContent).toBe('')
    act(()=>{vi.advanceTimersByTime(1)})
    expect(host.textContent).toBe('Still waiting…')
    render('second')
    expect(host.textContent).toBe('')
    act(()=>{vi.advanceTimersByTime(10000)})
    render('second',false)
    expect(host.textContent).toBe('')
    render('third')
  } finally {act(()=>root.unmount());vi.useRealTimers()}
})
