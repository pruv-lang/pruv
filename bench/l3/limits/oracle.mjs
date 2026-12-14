import {readFileSync,writeFileSync} from 'node:fs';
import {stripTypeScriptTypes} from 'node:module';
import {strict as assert} from 'node:assert';
import {cases,transitions} from './generator.mjs';

const source = path => readFileSync(process.argv[2]+'/src/'+path+'.ts','utf8');
function load(src,env,names) {
  const js=stripTypeScriptTypes(src.replace(/^import .*$/gm,'')).replace(/^export /gm,'');
  return Function(...Object.keys(env), '"use strict";\n'+js+'\nreturn {'+names+'};')(...Object.values(env));
}
assert.equal(process.env.TZ,'UTC');
const core=load(source('shared/i18n/core'),{},'makeText,uiLanguage');
const wireSource=source('shared/i18n/wire');
const dicts=Object.fromEntries([...wireSource.matchAll(/^import \* as (\w+)/gm)].map(m=>[m[1],{}]));
const wire=load(wireSource,{...core,...dicts},'wire,WireError');
const rules=load(source('logic/limit-now'),{},'isRequestOnly,evidenceAlive,hasLiveLimitEvidence,nextLimitChangeAt,isLimitedNow,creditsAvailable,limitBlocksPicked,limitBlocksNoCredits,limitSpendsCredits,limitSpendState,resetIsNear');
const api=load(source('backend/limits').replace(/^export \{.*$/gm,''),{...wire,...rules},
  'parseResetText,parseClaudeUsage,claudeEventWindows,codexWindows,codexCredits,codexResetCredits,mergeLimits,queriedLimitsInfo,withoutRequestOnlyWindows,withLimitEvidence,grokLimitTextWindows,grokBillingWindows,agyQuotaWindows');

const str=v=>typeof v==='string'?'s'+Buffer.from(v).toString('hex'):'-';
const bool=v=>typeof v==='boolean'?+v:'-';
const num=v=>typeof v==='number'?(Object.is(v,-0)?'-0':v):'-';
const bits=v=>{
  if(v===undefined)return '-';
  const b=Buffer.alloc(8);
  b.writeDoubleBE(v);
  return b.toString('hex');
};
const list=(a,f)=>[a.length,...a.flatMap(f)];
const opt=(v,f)=>v?[1,...f(v)]:[0];
const args=w=>str(JSON.stringify(w?.args));
const windows=ws=>list(ws,w=>[str(w.id),str(w.scope),num(w.minutes),str(w.label),str(w.labelI18n?.key),
  args(w.labelI18n),bits(w.usedPercent),str(w.resetsAt),str(w.resetsText),str(w.checkedAt)]);
const credits=c=>opt(c,v=>[bool(v.hasCredits),bool(v.unlimited),str(v.balance)]);
const reset=c=>opt(c,v=>[v.available,str(v.earliestExpiresAt)]);
const limits=l=>opt(l,v=>[...windows(v.windows),...credits(v.credits),...reset(v.resetCredits),str(v.checkedAt),
  str(v.attemptedAt),bool(v.checking),str(v.error),str(v.errorI18n?.key),args(v.errorI18n)]);
const result=f=>{
  try{return ['ok',...windows(f())];}
  catch(e){assert(e instanceof wire.WireError);return [e.i18n.key,str(e.message)];}
};
const record=x=>x&&typeof x==='object'&&!Array.isArray(x)?x:undefined;
const entry=e=>[num(e?.usedPercent),num(e?.windowDurationMins),num(e?.resetsAt)];
function encode(v){
  const s=record(v),c=record(s?.credits),r=record(s?.rateLimitResetCredits);
  const b=record(s?.config),p=record(b?.currentPeriod);
  return [...list(Object.entries(s??{}),([k,x])=>[str(k),num(record(x)?.utilization),num(record(x)?.resetsAt)]),
    ...entry(record(s?.primary)),...entry(record(s?.secondary)),bool(c?.hasCredits),bool(c?.unlimited),str(c?.balance),
    num(r?.availableCount),...list(Array.isArray(r?.credits)?r.credits:[],x=>[str(x?.status),str(x?.resetType),num(x?.expiresAt)]),
    num(b?.creditUsagePercent),str(p?.type),str(p?.end)];
}
const inputs=[],answers=[];
for(const [kind,now,v] of cases()){
  const date=new Date(now);
  let row,out;
  if(kind==='T'){
    row=[str(v),...list(transitions,([z,t,m])=>[str(z),t,m])];
    out=[str(api.parseResetText(v,date)),...windows(api.parseClaudeUsage(v,date)),
      ...windows(api.grokLimitTextWindows(v,date)),...result(()=>api.agyQuotaWindows(v,date))];
  }else if(kind==='E'){
    row=encode(v);
    out=[...windows(api.claudeEventWindows(v,date)),...windows(api.codexWindows(v,date)),
      ...credits(api.codexCredits(v)),...reset(api.codexResetCredits(v)),...result(()=>api.grokBillingWindows(v,date))];
  }else{
    const {engine:e,info:i,previous:p,windows:ws,credits:c,reset:r}=v,l=i.limits;
    row=[str(e),str(i.state),str(i.limitResetsAt),...limits(l),...limits(p),...windows(ws),...credits(c),...reset(r)];
    const q=api.queriedLimitsInfo(i,ws,c,r,date);
    const evidence=api.withLimitEvidence(i,p,now);
    assert.deepEqual(evidence,{...i,state:evidence.state});
    out=[...list(l?.windows??[],w=>[+rules.isRequestOnly(w),+rules.evidenceAlive(w,now)]),
      +rules.hasLiveLimitEvidence(l,now),bits(rules.nextLimitChangeAt(i,now)),+rules.isLimitedNow(i,now),
      +rules.creditsAvailable(l),+rules.limitBlocksPicked(e,i,false,now),+rules.limitBlocksPicked(e,i,true,now),
      +rules.limitBlocksNoCredits(e,i,now),+rules.limitSpendsCredits(e,i,now),rules.limitSpendState(e,i,now),
      +rules.resetIsNear(i.limitResetsAt,now),...limits(api.withoutRequestOnlyWindows(l)),str(evidence.state),
      ...limits(api.mergeLimits(l,ws,false,date)),...limits(api.mergeLimits(l,ws,true,date)),...limits(q.limits),str(q.state)];
  }
  inputs.push([kind,now,...row].join(' '));
  answers.push([kind,...out].join(' '));
}
for(const [name,rows] of [['inputs',inputs],['oracle',answers]])writeFileSync('work/'+name,rows.join('\n')+'\n');
