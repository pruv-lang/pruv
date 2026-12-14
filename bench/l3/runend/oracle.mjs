import {readFileSync,writeFileSync} from 'node:fs';
import {stripTypeScriptTypes} from 'node:module';
import assert from 'node:assert/strict';
import {cases} from './generator.mjs';

const ts=name=>readFileSync(process.argv[2]+'/src/'+name+'.ts','utf8');
const fn=(file,name)=>ts(file).match(new RegExp('^export function '+name+'\\b[^]*?^}', 'm'))[0];
const provider=ts('backend/provider-accounts');
const wires=ts('shared/i18n/wire');
const engine=ts('backend/engine-contract');
const source=[
  ts('shared/i18n/core'),ts('shared/i18n/wire-work'),
  wires.slice(wires.indexOf('export type WireKey'),wires.indexOf('// ----')),
  ts('shared/reply-blocks'),ts('shared/common-memory'),'const {splitReply,visibleReply}=(()=>{',ts('logic/reply-blocks'),'return {splitReply,visibleReply}})();',
  'const {turnDisplay,displayText}=(()=>{',ts('logic/narration'),'return {turnDisplay,displayText}})();',
  ts('shared/session-run').match(/^export const ATTACHMENTS_PER_REQUEST = .*$/m)[0],
  'let everKeys,everKeysEscaped;',
  provider.match(/^export const REDACTED = .*$/m)[0],
  provider.match(/^export function redactProviderKeys\([^]*?^function tablesOf\([^]*?^}/m)[0],
  engine.match(/^export class ExecutionUnknownError .*$/m)[0],
  // Node 26 strips types only. Expand TS parameter properties before stripping.
  engine.match(/^export class EngineFailure [^]*?^}/m)[0].replaceAll('readonly ','')
    .replace('super(message);','super(message); Object.assign(this,{failure,cause,i18n,windows});'),
  ts('backend/requests/common').match(/^export const message = .*$/m)[0],
  fn('backend/requests/common','firstLine'),fn('backend/app-actions','deliveryOnly'),
  fn('backend/app-actions','sameSentFrom'),fn('backend/budget-ref','sameBudgetRef'),
  fn('backend/wire-reason','wireReason'),ts('backend/run-end')
].join('\n').replace(/^import .*$/gm,'');
const api=Function('"use strict";\n'+stripTypeScriptTypes(source.replace(/^export /gm,''))+
  '\nreturn {configure(k,e){everKeys=new Set(k);everKeysEscaped=new Set(e)},EngineFailure,ExecutionUnknownError,'+
  'WireError,wireReason,splitReply,redactProviderKeys,turnDisplay,autoOrigin,turnEndNotice,setProgress,'+
  'withNoteBlocks,settleTurnFailure,stoppedHold,queueHoldAfter,queuedOnlyAfterEnd,releaseHoldText,'+
  'holdForRecovery,cancelRecoveryIn,waitingSendRefusal,takeQueueBatch,queuedTurnSpec,supersedePendingPlans};')();
function check(file,type,obj){
  const body=ts('shared/'+file).split('export interface '+type+' ')[1].split('\n}')[0];
  for(const [,name] of body.matchAll(/^  (\w+)\??:/gm))assert.notEqual(obj[name],undefined,type+'.'+name);
}
const str=x=>'s'+Buffer.from(x).toString('hex');
const bit=x=>+Boolean(x);
const list=(xs,f)=>[xs?.length??0,...(xs??[]).flatMap(f)];
const opt=(x,f)=>x===undefined?[0]:[1,...[f(x)].flat()];
const os=x=>opt(x,str),json=x=>str(JSON.stringify(x)),oj=x=>opt(x,json);
const wire=w=>[str(w.key),...list(Object.entries(w.args??{}),([k,v])=>[str(k),str(String(v)),bit(typeof v==='number')])];
const hold=h=>[str(h.text),...wire(h.i18n)];
function refusal(q){
  const e=api.waitingSendRefusal(q.waitingFor);
  assert(e instanceof api.WireError);
  return [2,str(e.message),...os(e.failure),...os(e.cause),...opt(e.i18n,wire)];
}
const wait=(w={})=>[str(w.batchId??''),bit(w.memory),bit(w.prep),bit(w.engineUpdate),str(w.admin??''),bit(w.children)];
const sender=a=>[str(a.via),str(a.deviceId??''),bit(a.ai),...os(a.ai?.sessionTitle),str(a.sessionId??''),
  str(a.turnId??''),...os(a.chainId),...opt(a.chainCount,Number),bit(a.scheduled),json(a)];
const file=f=>[str(f.id),json(f)];
const receipt=r=>[str(r.hostId),str(r.requestId)];
const queue=q=>[str(q.id),str(q.text),str(q.createdAt),str(q.state),bit(q.delivery),...list(q.attachments,file),
  ...opt(q.sentFrom,sender),bit(q.aiWritten),...opt(q.budget,b=>[str(b.sessionId),str(b.budgetId)]),...wait(q.waitingFor),
  str(q.continuation??''),bit(q.folderWait),...oj(q.execution),...os(q.settingsTopic),...oj(q.requestSource),
  ...os(q.originApproval),bit(q.omitMissingFolders),...oj(q.autoContinue),...oj(q.startChoice),...os(q.mode),
  ...os(q.planOf),...os(q.reviseOf),...os(q.heldFor),...os(q.heldReason),...opt(q.heldReasonI18n,wire)];
const turn=t=>[str(t.id),str(t.status),str(t.completedAt??''),...os(t.plan?.status),...os(t.recovery?.origin),
  ...os(t.autoContinue?.of),...list(t.steers,x=>[x.delivery?.length??0,str(x.status),str(x.sentFrom?.via??'')]),
  str(t.sentFrom?.via??''),bit(t.delivery),str(t.prompt),t.attachments?.length??0,...os(t.recoveryEnd),str(t.progress),
  ...opt(t.progressI18n,wire),...os(t.error),...opt(t.errorI18n,wire),...os(t.failure),...os(t.failureCause),str(t.reply),...oj(t.report)];
const session=s=>[...list(s.turns,turn),...list(s.queue,queue),...opt(s.recovery,r=>[str(r.turnId),str(r.next.origin)])];
const blocks=p=>[...oj(p.report),...list(p.suggestions,str),...list(p.memory,str)];
const parsed=p=>[str(p.body),...blocks(p)];
const activity=a=>[str(a.kind),...os(a.detail),str(a.title),...blocks(api.splitReply(api.redactProviderKeys(a.detail??a.title)))];
const view=v=>[...list(v.notes,n=>str(n.text)),str(v.body),str(v.last??'')];
const notice=n=>[str(n.kind),str(n.turnId),bit(n.planPending),bit(n.auto),str(n.body),...opt(n.bodyI18n,wire)];
function makeError(e){
  switch(e.kind){
    case 'engine':return new api.EngineFailure(e.message,e.failure,e.cause,e.i18n);
    case 'unknown':return new api.ExecutionUnknownError(e.message);
    case 'wire':return new api.WireError(e.i18n,e.message);
    case 'abort':return Object.assign(new Error(e.message),{name:'AbortError'});
    default:return e.message;
  }
}
const inputs=[],oracle=[];
for(const {s,userFirst,waitingBatchId,waiting,origin,end,refs,running,error:e,local,keys,escaped,progress,progressWire} of cases()){
  const t=s.turns[0];
  if(!inputs.length){
    check('contracts','Session',s);check('contracts','Turn',t);
    check('queued-request','QueuedRequest',s.queue[0]);check('session-run','Steer',t.steers[0]);
    check('request-source','RequestSourceFields',s.queue[0]);check('request-source','RequestSourceFields',t.steers[0]);
    check('recovery-types','PendingRecovery',s.recovery);check('recovery-types','TurnRecovery',t.recovery);
  }
  api.configure(keys,escaped);
  const p=api.splitReply(t.reply);
  const reason=api.wireReason(Object.assign(new Error(t.error??''),{i18n:t.errorI18n}));
  inputs.push([...session(s),bit(userFirst),str(waitingBatchId),bit(waiting),str(origin),str(end??'cancelled'),
    ...list(refs,receipt),...list(running,str),['engine','unknown','wire','abort','other'].indexOf(e.kind),
    str(e.message),...os(e.failure),...os(e.cause),...opt(e.i18n,wire),bit(local),...list(keys,str),...list(escaped,str),
    str(progress),...opt(progressWire,wire),...parsed(p),...list(t.activity,activity),...view(api.turnDisplay(t,false)),
    str(reason.reason),str(reason.reasonEn)].join(' '));
  const batch=api.takeQueueBatch(s.queue,userFirst,waitingBatchId);
  const index=q=>s.queue.indexOf(q);
  const spec=x=>[str(x.id),...oj(x.requestSource),str(x.text),...list(x.attachments,file),...list(x.fromQueue,index),
    ...list(x.receiptRefs,receipt),...opt(x.sentFrom,sender),...os(x.originApproval),bit(x.aiWritten),bit(x.omitMissingFolders),
    ...oj(x.autoContinue),...oj(x.execution),...os(x.settingsTopic),...oj(x.startChoice),...os(x.mode),
    ...os(x.approvePlan?.planTurnId),...os(x.reviseOf)];
  const isRun=id=>running.includes(id);
  const changed=structuredClone(s),released=structuredClone(s),failure=structuredClone(t),update=structuredClone(t);
  const held=api.holdForRecovery(changed,origin),before=session(changed);
  const cancelled=api.cancelRecoveryIn(changed,end);
  api.supersedePendingPlans(changed.turns,t.id);
  api.releaseHoldText(released,origin);
  api.settleTurnFailure(failure,makeError(e),local);
  api.setProgress(update,progress,progressWire);
  oracle.push([...hold(api.stoppedHold()),...hold(api.queueHoldAfter(t,waiting)),bit(api.queuedOnlyAfterEnd(t,s.queue)),
    ...list(s.queue,refusal),...list(batch,index),
    ...opt(batch.length?api.queuedTurnSpec(batch,refs):undefined,spec),
    ...opt(api.autoOrigin(t,s.turns,isRun),x=>['ai','delivery','schedule'].indexOf(x)),
    ...opt(api.turnEndNotice(t,s.turns,isRun),notice),...turn(failure),...turn(update),...parsed(api.withNoteBlocks(p,t.activity)),
    bit(held),...before,bit(cancelled),...session(changed),...session(released)].join(' '));
}
for(const [name,rows] of Object.entries({inputs,oracle}))writeFileSync('work/'+name,rows.join('\n')+'\n');
console.log(inputs.length,'rows');
