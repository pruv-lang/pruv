import {readFileSync,writeFileSync} from 'node:fs';
import {stripTypeScriptTypes} from 'node:module';
import assert from 'node:assert/strict';
import {cases} from './generator.mjs';

const ts=name=>readFileSync(process.argv[2]+'/src/'+name+'.ts','utf8');
const fn=(file,name)=>ts(file).match(new RegExp('^export function '+name+'\\b[^]*?^}', 'm'))[0];
const provider=ts('backend/provider-accounts');
const source=[
  'let everKeys,everKeysEscaped;',
  provider.match(/^export const REDACTED = .*$/m)[0],
  provider.match(/^export function redactProviderKeys\([^]*?^function tablesOf\([^]*?^}/m)[0],
  fn('backend/requests/common','firstLine'),fn('backend/run-record','deliveryPending'),
  fn('backend/delivery-queue','delegationUndelivered'),fn('backend/delivery-queue','steerLive'),
  fn('shared/engine-text','engineText'),
  'const ENGINE_TEXT = {'+ts('shared/engine-text').match(/^  restartResults: [^]*?^  } },/m)[0]+'};',
  ts('backend/restart-blockers').replace(/^import .*$/gm,'')
].join('\n');
const api=Function('"use strict";\n'+stripTypeScriptTypes(source).replace(/^export /gm,'')+
  '\nreturn {configure(k,e){everKeys=new Set(k);everKeysEscaped=new Set(e)},writeSettled,restartBlockersOf,'+
  'restartNoticeLines,askWithFreshNotices,saveRestartAsk,settleRestartNotices};')();
function check(file,type,obj){
  const body=ts('shared/'+file).split('export interface '+type+' ')[1].split('\n}')[0];
  for(const [,name] of body.matchAll(/^  (\w+)\??:/gm))assert.notEqual(obj[name],undefined,type+'.'+name);
}
const str=x=>x===undefined?'-':'s'+Buffer.from(x).toString('hex');
const bit=x=>+Boolean(x);
const list=(xs,f)=>[xs?.length??0,...(xs??[]).flatMap(f)];
const opt=(x,f)=>x===undefined?[0]:[1,...f(x)];
const ask=({next,...rest})=>[str(next),str(JSON.stringify(rest))];
const item=d=>[str(d.id),str(d.mode??''),str(d.status),str(d.task??''),str(d.origin),str(d.unknownProcess),
  str(d.unknownReleasedAt),str(d.deliveredTurnId),str(d.correctedAt),str(d.correctionDeliveredTurnId),
  bit(d.deliveryCanceled),bit(d.restartNotice),str(d.interruption),str(d.result),bit(d.hasResult),bit(d.archived?.result),
  ...opt(d.write,w=>[bit(w.outcome),...list(w.attempts,a=>bit(a.resultUnknown))])];
const queued=({delivery,...q})=>[str(q.state),str(q.waitingFor?.stuck),...list(delivery,str),bit(delivery!==undefined),
  str(q.text),q.attachments?.length??0,str(JSON.stringify(q))];
const turn=t=>[str(t.id),str(t.status),...list(t.steers,v=>[str(v.status),...list(v.delivery,str)]),...opt(t.restartAsk,ask)];
const session=s=>[...list(s.delegations,item),...list(s.queue,queued),...list(s.turns,turn)];
const inputs=[],oracle=[];
assert.equal(api.writeSettled(undefined),false);
for(const {s,ask:a,known,noticed,keys,escaped} of cases()){
  if(!inputs.length){
    check('contracts','Session',s);check('contracts','Turn',s.turns[0]);
    check('delegation-types','Delegation',s.delegations[0]);
    check('delegation-types','DelegationWrite',s.delegations[0].write);
    check('delegation-types','DelegationAttempt',s.delegations[0].write.attempts[0]);
    check('queued-request','QueuedRequest',s.queue[0]);check('session-run','Steer',s.turns[0].steers[0]);
    check('request-source','RequestSourceFields',s.queue[0]);check('request-source','RequestSourceFields',s.turns[0].steers[0]);
    check('turn-parts','RestartAsk',a);
  }
  api.configure(keys,escaped);
  const b=api.restartBlockersOf(s);
  const rows=xs=>list(xs,d=>s.delegations.indexOf(d));
  const before=structuredClone(s);
  const target=structuredClone(s);
  api.settleRestartNotices(target,noticed,'target');
  for(const language of ['ko','en']){
    inputs.push([...session(s),...ask(a),...list(known,str),...list(noticed,str),bit(language==='ko'),
      ...list(keys,str),...list(escaped,str)].join(' '));
    const text=api.restartNoticeLines(b.notices,b.parked,language);
    const fresh=api.askWithFreshNotices(a,b,new Set(known),language);
    let saved;
    const success=api.saveRestartAsk(copy=>{saved=copy},s,'target',fresh??a);
    const failure=api.saveRestartAsk(()=>{throw 'disk'},s,'target',fresh??a);
    assert.deepEqual(s,before);
    oracle.push([...list(s.delegations,d=>bit(api.writeSettled(d))),...rows(b.running),...rows(b.waiting),
      ...rows(b.notices),...rows(b.parked),str(text),...opt(fresh,ask),str(success?.error),str(failure?.error),
      ...session(saved),...session(target)].join(' '));
  }
}
for(const [name,rows] of Object.entries({inputs,oracle}))writeFileSync('work/'+name,rows.join('\n')+'\n');
console.log(inputs.length,'rows');
