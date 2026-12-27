import {text} from '../../../platform/language.ts';
import type {CompanionState,MainTarget} from '../../../platform/companion';
import {AgentPreview,AgentTile} from './AgentTile';
import {PermissionPrompt} from './PermissionPrompt';
import './panel.css';

export function CompanionPanel({panel,status,onClose,onNavigate,onChat,onCall,inCall,onSelect,selecting,sound,soundPending,onSound,error}:{
  panel:CompanionState['panel'];status:string;onClose:()=>void;onNavigate:(target:MainTarget)=>void;
  onChat:()=>void;onCall:()=>void;inCall:boolean;onSelect:(slug:string)=>void;selecting:boolean;sound:boolean;soundPending:boolean;
  onSound:()=>void;error:string;
}){
  const bound=panel.agents.find(agent=>agent.bound);
  const {count,bound:requests}=panel.waiting;
  return <section className="aylul-panel" aria-label={text('panel.region')}>
    <header className="aylul-panel-head">
      <strong>{text('panel.name')}</strong>
      <button type="button" className={count>0?'aylul-panel-pill aylul-panel-pill-waiting':'aylul-panel-pill'} aria-label={text('panel.requests')} title={text('panel.openOldest')} disabled={count===0} onClick={()=>onNavigate('oldestWaiting')}>{count===0?text('panel.ready'):text('panel.waiting',{count})}</button>
      <button type="button" className="aylul-panel-close" aria-label={text('panel.close')} onClick={onClose}>×</button>
    </header>
    <nav className="aylul-panel-topbar" aria-label={text('panel.navigation')}>
      <button type="button" aria-current="page">{text('panel.home')}</button>
      <button type="button" onClick={onChat}>{text('panel.chat')}</button>
      <button type="button" onClick={()=>onNavigate('newAgent')}>{text('panel.newAgent')}</button>
      <button type="button" onClick={()=>onNavigate('settings')}>{text('panel.settings')}</button>
      <button type="button" aria-pressed={sound} disabled={soundPending} onClick={onSound}>{text('panel.sound')}</button>
    </nav>
    <div className="aylul-panel-body">
      <section className={requests[0]?'aylul-bound-card aylul-bound-card-asking':'aylul-bound-card'} aria-label={text('panel.bound')}>
        {bound?<>
          <AgentPreview color={bound.color} outfit={bound.outfit} size={requests[0]?64:112}/>
          <h2 dir="auto">{bound.name}</h2>
          {bound.description&&<p dir="auto">{bound.description}</p>}
          <span className="aylul-panel-status">{status}</span>
          {requests[0]&&<PermissionPrompt request={requests[0]}/>}
          <div className="aylul-bound-actions">
            <button type="button" className="aylul-panel-primary" disabled={inCall} onClick={onCall}>{text('panel.call')}</button>
            <button type="button" onClick={onChat}>{text('panel.write')}</button>
            <button type="button" aria-label={text('panel.agentSettings')} onClick={()=>onNavigate('agentSettings')}>{text('panel.settings')}</button>
            <button type="button" onClick={()=>onNavigate('bound')}>{text('panel.open')}</button>
          </div>
        </>:<>
          <h2>{text('message.choose')}</h2>
          <p>{text('panel.pick')}</p>
        </>}
      </section>
      <div className="aylul-panel-agents" role="group" aria-label={text('panel.agents')}>
        {panel.agents.map(agent=><AgentTile key={agent.slug} agent={agent} disabled={selecting} onSelect={()=>onSelect(agent.slug)}/>)}
        <button type="button" className="aylul-agent-tile aylul-agent-new" aria-label={text('panel.createAgent')} onClick={()=>onNavigate('newAgent')}><span aria-hidden="true" className="aylul-agent-plus">+</span><span>{text('panel.newAgent')}</span></button>
      </div>
    </div>
    {error&&<p role="alert" className="aylul-panel-error">{error}</p>}
  </section>;
}
