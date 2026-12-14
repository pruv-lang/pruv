import {readFileSync,writeFileSync} from 'node:fs';
import {stripTypeScriptTypes} from 'node:module';
import assert from 'node:assert/strict';
import {cases} from './generator.mjs';

const ts=file=>readFileSync(process.argv[2]+'/src/'+file+'.ts','utf8');
const fn=(file,name)=>ts('backend/'+file).match(new RegExp('^export function '+name+'\\b[^]*?^}', 'm'))[0];
const constant=(file,name)=>ts(file).match(new RegExp('^export const '+name+' = .*$', 'm'))[0];
const wire=ts('shared/i18n/wire');
const source=[
  ts('shared/i18n/core'),
  ...['work','requests'].map(n=>'const '+n+'=(()=>{\n'+ts('shared/i18n/wire-'+n)+'\nreturn {ko,en}})();'),
  'const ko={...work.ko,...requests.ko}, en={...work.en,...requests.en};',
  wire.slice(wire.indexOf('export const t ='),wire.indexOf('export function wireOf')),
  constant('backend/inputs/common','BY_MAX'),constant('backend/requests/common','identifier'),
  constant('shared/requests/command-allows','COMMAND_ALLOWS_MAX'),
  fn('app-actions','sameSentFrom'),fn('steer-steps','adoptableOrigin'),
  fn('approval-shapes','validAnswers'),fn('approval-shapes','sameAnswers'),
  fn('command-allows','sameCommandAllowKey'),fn('command-allows','addCommandAllow'),
  ts('backend/run-end').match(/^export function setProgress.*$/m)[0],
  ts('backend/approval-answer'),ts('backend/approval-respond')
].join('\n').replace(/^import .*$/gm,'').replace(/^export /gm,'');
const now='2026-12-14T01:02:03.456Z',uuid='12345678-1234-1234-1234-123456789abc';
const api=Function('Date','randomUUID','"use strict";\n'+stripTypeScriptTypes(source)+
  '\nreturn {respondApproval,copyApprovalTurn,wire,WireError,wireKo,wireLocal};')(
    class extends Date {constructor(){super(now)}},()=>uuid);
const opt=x=>x??null;
const checkError={key:'wireRequests.approval.notFound',fallback:'합성 경로 오류',code:'synthetic-path'};
const checkWire=api.wire(checkError.key);
checkError.ko=api.wireKo(checkWire);
checkError.en=api.wireLocal(checkWire,checkError.fallback,'en');
const src=x=>x==='local'?1:x==='device'?2:0;
const by=x=>x?{session:x.sessionId,turn_id:x.turnId}:null;
const sender=x=>x?{via:x.via,device:x.deviceId??'',ai:!!x.ai,scheduled:x.scheduled===true,
  session:x.sessionId??'',turn_id:x.turnId??'',payload:JSON.stringify(x)}:null;
const answers=x=>x?Object.entries(x).map(([key,value])=>({key,value})):null;
const allow=x=>({...x,from:src(x.from)});
const msg=x=>x?{key:x.key,args:Object.entries(x.args??{}).map(([name,v])=>({name,value:String(v),numeric:typeof v==='number'}))}:null;
function approval(a){
  const {status,answeredBy,answeredDevice,answeredFrom,answeredAi,allowedFor,handoffNext,raisedToFull,
         scope,resolvedAt,answers:map,mcp,...payload}=a;
  if(mcp){payload.mcp={...mcp};delete payload.mcp.remember}
  return {id:a.id,attempt:a.attemptId??'',kind:a.kind,status,cwd:a.cwd,command:a.command??'',
    tool:opt(a.repeat?.tool),plan:opt(a.appAction?.plan?.state),mcp:!!mcp,remember:!!mcp?.remember,
    questions:(a.questions??[]).map(({question,header,options,multiSelect})=>({question,header,options,multi_select:multiSelect})),
    answers:answers(map),scope:opt(scope),allowed:allowedFor==='session',agent:handoffNext==='agent',
    raised:opt(raisedToFull?.from),resolved:opt(resolvedAt),by:opt(answeredBy),device:opt(answeredDevice),
    source:src(answeredFrom),author:by(answeredAi),payload:JSON.stringify(payload)};
}
function turn(t){
  const {status,progress,progressI18n,execution,approvals,sentFrom,...payload}=t;
  if(execution){payload.execution={...execution};delete payload.execution.approval}
  return {id:t.id,attempt:t.attemptId??'',status,execution:!!execution,engine:execution?.engine??'',
    mode:opt(execution?.approval),approvals:(approvals??[]).map(approval),sender:sender(sentFrom),
    progress:progress??'',progress_wire:msg(progressI18n),payload:JSON.stringify(payload)};
}
function doc(x){
  if(x===undefined)return [];
  const nodes=[{key:'',value:null}];
  function fill(i,v){
    if(v===null)nodes[i].value=['N'];
    else if(typeof v==='object'){
      const entries=Object.entries(v),lo=nodes.length;
      for(const [key] of entries)nodes.push({key,value:null});
      nodes[i].value=[Array.isArray(v)?'A':'O',lo,nodes.length];
      entries.forEach(([,value],j)=>fill(lo+j,value));
    }else nodes[i].value=[{boolean:'B',number:'D',string:'T'}[typeof v],v];
  }
  fill(0,x);return nodes;
}
function input({session:s,request:r,from,d}){
  return [{id:s.id,path:s.projectPath,settings:!!s.settingsAssistant,policy:opt(s.approvalOverride),
    turns:s.turns.map(turn),allows:(s.commandAllows??[]).map(allow)},
    {session:r.sessionId,turn_id:r.turnId,attempt:r.attemptId,approval_id:r.approvalId,decision:r.decision,
     scope:opt(r.scope),allow:opt(r.allowFor),handoff:opt(r.handoff),raise:!!r.raiseToFull,remember:!!r.remember,
     content:r.content!==undefined,by:opt(r.by),device:opt(r.byDevice),source:opt(r.byFrom),author:by(r.byAi)},
    doc(r.answers),{found:!d.missing,current:d.current??true,aborted:!!d.aborted,waiting:d.waiting??true,consent:d.consent??true,
      plan_stop:d.planStop??true,claim:sender(d.claim?.from),action_scope:d.actionScope??'once',fail_check:d.failCheck??0,check_error:checkError,
      fail_save:!!d.failSave,now,uuid,sender:sender(from)}];
}
function observe({session:s,request:r,from,d}){
  const before=structuredClone(s), index=s.turns.findIndex(t=>t.id===r.turnId);
  const live=s.turns[index],a=live?.approvals?.find(x=>x.id===r.approvalId),plan=a?.appAction?.plan;
  const out={calls:[],error:null,snapshot:null,adopted:false,decision:null,edit:null,committed:false,elicited_by:null};
  const call=(name,arg='')=>out.calls.push({name,arg});
  out.copy=null;
  if(a){
    const copy=api.copyApprovalTurn(s,live,a);
    out.copy=turn(copy.updatedTurn);
    assert.notEqual(copy.updatedTurn,live);
    assert.notEqual(copy.updatedApproval,a);
    assert.equal(copy.updated.turns[index],copy.updatedTurn);
    assert.equal(copy.updatedApproval,copy.updatedTurn.approvals.find(item=>item.id===a.id));
    assert.deepEqual(copy.updated,s);
  }
  const hydrated=live?.approvals;
  if(d.hydrate)delete live.approvals;
  let checks=0,saved;
  const deps={
    session(id){call('session',id);if(!d.missing)return s},
    fillTurn(_,t){call('fillTurn',t.id);if(d.hydrate)t.approvals=hydrated},
    isCurrent(_,t){call('isCurrent',t.id);return d.current??true},
    activeAborted(id){call('activeAborted',id);return !!d.aborted},
    activeClaim(id){call('activeClaim',id);return d.claim},
    waiting(id){call('waiting',id);return d.waiting??true},
    checkedProject(path){call('checkedProject',path);
      if(++checks===d.failCheck)throw new api.WireError(checkWire,checkError.fallback,checkError.code);
      return path},
    approvalConsent(){call('approvalConsent');return d.consent??true},
    save(next){
      call('save',next.id);
      assert.deepEqual(s,before);
      assert.notEqual(next.turns[index],live);
      next.turns.forEach((t,i)=>{if(i!==index)assert.equal(t,s.turns[i])});
      saved=structuredClone(next);
      const progress=next.turns[index].progressI18n;
      out.edit={index,turn:turn(next.turns[index]),full:next.approvalOverride==='full',
        labels:{ko:api.wireKo(progress),en:api.wireLocal(progress,'','en')},
        allows:next.commandAllows===s.commandAllows?null:next.commandAllows.map(allow)};
      if(d.failSave)throw new Error('fault');
      out.committed=true;
    },
    storageFault(e){call('storageFault',e.message)},stop(id){call('stop',id)},
    requestPlanStop(id){call('requestPlanStop',id);return d.planStop??true},
    actionScope(_,scope){call('actionScope',scope);return d.actionScope??'once'},
    releaseApproval(id,decision){call('releaseApproval',id);out.decision=decision},
    changed(id){call('changed',id)},snapshot(id){call('snapshot',id);return {result:'snapshot'}},
    respondElicitation(_,t,item,q){call('respondElicitation',item.id);out.elicited_by=by(q.byAi);return {result:'elicitation'}}
  };
  try{
    const result=api.respondApproval(deps,r,from);
    out.snapshot=result.result;out.adopted=!!result.originAdopted;
  }catch(e){
    if(!(e instanceof api.WireError))throw e;
    out.error={code:opt(e.code),key:e.i18n.key,fallback:e.message,ko:api.wireKo(e.i18n),en:api.wireLocal(e.i18n,e.message,'en')};
  }
  assert.deepEqual(s,out.committed?saved:before);
  assert.equal(a?.appAction?.plan,plan);
  return out;
}
function check(file,type,obj){
  const body=ts('shared/'+file).split('export interface '+type+' ')[1].split('\n}')[0];
  for(const [,name] of body.matchAll(/^  (\w+)\??:/gm))assert.notEqual(obj[name],undefined,type+'.'+name);
}
const fixtures=Array.from(cases());
const full=fixtures.at(-2).session;
check('contracts','Session',full);
check('contracts','Turn',full.turns[1]);
check('approval','Approval',full.turns[1].approvals[1]);
check('approval','RespondApprovalRequest',fixtures.find(x=>x.request.noElicitation&&x.request.handoff).request);
const rows=fixtures.map(x=>{
  const args=input(x);
  const idx=x.session.turns.findIndex(t=>t.id===x.request.turnId&&t.approvals?.some(a=>a.id===x.request.approvalId));
  return [[...args,idx===-1?null:idx],observe(x)];
});
writeFileSync('work/cases.json',JSON.stringify(rows));
