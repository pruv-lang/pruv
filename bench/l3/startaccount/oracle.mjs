import {readFileSync,writeFileSync} from 'node:fs';
import {stripTypeScriptTypes} from 'node:module';
import {strict as assert} from 'node:assert';
import {cases,engines,states,now} from './generator.mjs';

const source = path => readFileSync(process.argv[2]+'/src/'+path+'.ts','utf8');
const declaration = (path,name) => source(path).split('\n').find(s=>s.startsWith('export const '+name+':'));
function load(src,env,names) {
  const js=stripTypeScriptTypes(src.replace(/^import .*$/gm,'')).replace(/^export /gm,'');
  return Function(...Object.keys(env), '"use strict";\n'+js+'\nreturn {'+names+'};')(...Object.values(env));
}
const core=load(source('shared/i18n/core'),{},'makeText,defineKo,defineEn,withBatchim,uiLanguage');
const engine=load(source('shared/i18n/wire-engine'),core,'ko,en');
const dicts=Object.fromEntries([...source('shared/i18n/wire').matchAll(/^import \* as (\w+)/gm)].map(m=>[m[1],{}]));
const wire=load(source('shared/i18n/wire'),{...core,...dicts,engine},'wire,wireLocal,WireError');
const rules=load([declaration('shared/contracts','RETIRED_ENGINE_LABELS'),declaration('shared/contracts','ENGINE_LABELS'),
  declaration('shared/engine-model','STORED_MODEL_FALLBACKS'),...['limit-now','limit-scope','listed-model','start-pick'].map(n=>source('logic/'+n))].join('\n'),
  {},'LIMIT_REFRESH_MS,LIMIT_STALE_MS,ENGINE_LABELS,pickStartAccount,pickAvailableStartAccount,creditsAvailable');
const hooks=['',engines.join(','),engines.map(e=>e+'+credits').join(',')].map(raw=>
  load(source('backend/test-limits'),{process:{env:{LAIR_NEXT_TEST_LIMITS:raw}}},'withTestLimits').withTestLimits);
let test=0;
const api=load(source('backend/start-account'),{...rules,...core,...wire,withTestLimits:(e,info)=>hooks[test](e,info,now)},
  'engineLoginBlock,assertEngineLoginAvailable,startCandidates,choiceAccount,refreshStalePreferred,pickForStart,pickSendAccount,pickSendStart,receiptAccountKept,receiptHashSession,chainedChoice,pickRecoveryAccount');

// Test-only wire. '-' is absent and 's' is an empty string.
const str=s=>s==null?'-':'s'+Buffer.from(s).toString('hex');
const b=v=>v?1:0, eng=e=>e==null?'-':engines.indexOf(e);
const reason=r=>['no-model','limit','model-limit'].indexOf(r);
const list=(a,fn)=>a?[a.length,...a.flatMap(fn)]:['-'];
const identity=a=>a?[1,str(a.id),str(a.name)]:[0];
const choice=c=>[eng(c.engine),eng(c.toEngine),str(c.toModel),...identity(c.fromAccount),...identity(c.toAccount),
  reason(c.reason),b(c.credit),str(c.scope),b(c.allBlocked),str(c.resetAt),b(c.chatSwitched)];
const optChoice=c=>c?[1,...choice(c)]:[0];
function account(a) {
  const info=a.absent?{state:'unknown'}:a.info,l=info.limits;
  return [str(a.id),str(a.absent?undefined:a.name),b(!a.absent),str(a.blocked??''),b(a.removed),states.indexOf(info.state),
    str(info.account?.kind),b(a.metered),b(!a.absent&&a.creditUse),b(l?.credits?.hasCredits),b(l?.credits?.unlimited),
    str(l?.checkedAt??''),str(l?.attemptedAt??''),b(l?.checking),str(info.limitResetsAt??''),
    ...list(l?.windows??[],w=>[str(w.id),w.usedPercent,w.minutes??'-',str(w.resetsAt??''),str(w.checkedAt??''),str(w.scope)]),
    ...list(info.models,m=>[str(m.id),str(m.label),str(m.resolvedModel),str(m.labelI18n?.key??''),str(m.labelI18n?.args?.name),
      ...list(m.efforts,e=>[str(e.value),str(e.description??'')]),...list(m.speeds,s=>[str(s.id),str(s.label)])])];
}
function input(c) {
  return [eng(c.engine),str(c.model),str(c.effort),str(c.speed),str(c.preferredAccount),now,b(c.creditsAllowed),b(c.single),c.test,
    ...list(c.accounts,account),b(c.execution),b(c.recovery),b(c.runAs),b(c.legacy),str(c.stored),str(c.current),
    ...optChoice(c.prev),...choice(c.next),b(c.target),b(c.removed),b(c.english)].join(' ');
}
async function judge(c) {
  test=c.test;
  const {engine,model,effort,speed,preferredAccount,creditsAllowed,accounts,prev,next,current,stored}=c;
  const [login,...rest]=accounts;
  const q={engine,model,effort,speed,preferredAccount,creditsAllowed,now,checkSingleLimit:()=>c.single};
  const session={engine:c.legacy?undefined:engine,model,effort,speed,account:preferredAccount,runAs:c.runAs?{personId:'fixture',name:'참여자'}:undefined};
  const to={engine,model,account:preferredAccount};
  const spec={id:'turn',text:'테스트',attachments:[],execution:c.execution?{engine,model,effort,account:'A',mode:'execute'}:undefined,
    recovery:c.recovery?{turnId:'turn',pendingId:'id',chain:{kind:'resume',origin:'turn',resumes:1,waits:0,hops:0,overload:0,
      visited:['a'],accounts:{[engine]:'a'},deliverySlot:'id',from:to,to},to,select:true,effort,mode:'plan',answerLanguage:{code:'ko',name:'한국어',reason:'setting',changedFrom:'en'}}:undefined};
  const calls=[];
  const deps={engineInfo:()=>login.info,accountIds:()=>rest.map(a=>a.id),engineLoginBlocked:()=>!!login.removed,
    defaultCreditUse:()=>login.creditUse,engineLoginName:()=>login.name,accountMetered:id=>!!rest.find(a=>a.id===id)?.metered,
    accountReadiness:id=>{const a=rest.find(a=>a.id===id);return !a||a.absent?undefined:{...a,engine}},
    refresh:(e,id)=>calls.push([e,id])};
  async function refresh() {
    await Promise.resolve();
    if(!calls.length)return 0;
    assert.deepEqual(calls.splice(0),[[engine,preferredAccount]]);
    return 1;
  }
  const candidates=api.startCandidates(engine,preferredAccount,deps);
  api.refreshStalePreferred(engine,preferredAccount,candidates,now,deps);
  const out=[await refresh(),...list(candidates,a=>[str(a.account),states.indexOf(a.info.state),b(a.creditUse),b(a.metered),
    b(a.preferred),b(a.unusable),b(rules.creditsAvailable(a.info.limits)),a.info.limits?.windows.length??0]),
    ...identity(api.choiceAccount(engine,preferredAccount,deps))];
  for(const fn of [()=>api.pickForStart(q,deps),()=>api.pickForStart({...q,requireAvailable:true},deps),
      ()=>api.pickSendAccount(q,deps),()=>api.pickSendStart(session,spec,deps,now)]) {
    const s=fn();
    out.push(str(s?.account),...optChoice(s?.choice),b(s?.unavailable),await refresh());
  }
  const p=api.pickRecoveryAccount({engine,model,account:preferredAccount},creditsAllowed,now,deps);
  const sw=p?.switched,by=p?.blockedBy;
  out.push(b(p),str(p?.account),b(sw));
  if(sw) out.push(str(sw.fromAccount),reason(sw.reason),str(sw.scope),b(sw.credit));
  out.push(b(p?.credit),b(p?.blocked),str(p?.resetAt),b(by));
  if(by) out.push(reason(by.reason),str(by.scope));
  out.push(b(api.receiptAccountKept(stored,current,prev)),str(api.receiptHashSession({...session,account:current},stored,prev).account),
    ...choice(api.chainedChoice(prev,next)));
  const block=api.engineLoginBlock(engine,c.target?'대상':'대화',c.removed);
  let ok=true;
  try { api.assertEngineLoginAvailable(block); } catch(e) {
    assert(e instanceof wire.WireError);
    assert.equal(e.message,block.text); assert.deepEqual(e.i18n,block.i18n); ok=false;
  }
  out.push(b(ok),b(block));
  if(block) out.push(str(block.text),str(block.i18n.key),str(block.i18n.args.engine),str(wire.wireLocal(block.i18n,block.text,c.english?'en':'ko')));
  return out.join(' ');
}
const inputs=[],outputs=[];
for(const c of cases()) {inputs.push(input(c));outputs.push(await judge(c));}
writeFileSync('work/inputs',inputs.join('\n')+'\n');
writeFileSync('work/oracle',outputs.join('\n')+'\n');
