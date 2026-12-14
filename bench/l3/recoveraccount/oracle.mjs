import {readFileSync,writeFileSync} from 'node:fs';
import {stripTypeScriptTypes} from 'node:module';
import {strict as assert} from 'node:assert';
import {cases,now} from './generator.mjs';

const source = path => readFileSync(process.argv[2]+'/src/'+path+'.ts','utf8');
const declaration = (path,name) => source(path).split('\n').find(s=>s.startsWith('export const '+name+':'));
function load(src,env,names) {
  const js=stripTypeScriptTypes(src.replace(/^import .*$/gm,'')).replace(/^export /gm,'');
  return Function(...Object.keys(env), '"use strict";\n'+js+'\nreturn {'+names+'};')(...Object.values(env));
}
const core=load(source('shared/i18n/core'),{},'makeText,defineKo,defineEn,withBatchim,uiLanguage');
const work=load(source('shared/i18n/wire-work'),core,'ko,en');
const dicts=Object.fromEntries([...source('shared/i18n/wire').matchAll(/^import \* as (\w+)/gm)].map(m=>[m[1],{}]));
const wire=load(source('shared/i18n/wire'),{...core,...dicts,work},'wire,wireLocal,WireError');
assert.match(source('backend/role-policy-resolve'),/import .*listedModel.* from '..\/logic\/listed-model'/);
const rules=load([declaration('shared/engine-model','STORED_MODEL_FALLBACKS'),
  ...['limit-now','listed-model','records'].map(n=>source('logic/'+n))].join('\n'),
  {},'limitBlocksPicked,listedModel,copiedTurn,threadSlot');
const caps=load(source('backend/store').split('\n').filter(line=>/^export const DELIVERY_(IDS|TEXT)_MAX =/.test(line)).join('\n'),
  {},'DELIVERY_IDS_MAX,DELIVERY_TEXT_MAX');
let pending,delay;
function setTimeout(done,ms) {
  delay=ms;
  pending={done};
  queueMicrotask(done);
  return pending;
}
function clearTimeout(timer) {assert.equal(timer,pending); pending=undefined;}
const api=load(source('backend/recovery-account'),{...rules,...caps,...wire,setTimeout,clearTimeout},
  'planAccountContinue,chainDelivery,recoveryResetAt');
Date.now=()=>now;

const str=s=>s==null?'-':'s'+Buffer.from(s).toString('hex');
const b=v=>v?1:0;
const list=(a,f)=>[a.length,...a.flatMap(f)];
const strings=a=>list(a??[],str);
const optional=(v,f)=>v?[1,...f(v)]:[0];

function inputs(c) {
  const {session:s,chain,details}=c;
  return [b(c.lang==='en'),str(c.account),b(s.temporary),b(s.runAs),str(c.end),
    ...list(s.turns,item=>[str(item.id),...optional(details.get(item.id),d=>[
      ...strings(d.delegationIds),...strings(d.childIds),str(d.text)])]),
    ...optional(c.turn,t=>[str(t.id),str(t.status),str(t.failure),str(t.persistenceError),b(t.copiedFrom),b(t.imported),
      ...optional(t.execution,x=>[str(x.engine),str(x.model),str(x.account?.id),str(x.effort)])]),
    b(c.idle),b(c.pickable),b(c.ready),b(c.credit),now,str(chain.origin),str(chain.deliverySlot),
    ...optional(c.info,i=>[str(i.state),str(i.limitResetsAt??''),b(i.limits?.credits?.hasCredits),b(i.limits?.credits?.unlimited),
      ...list(i.limits?.windows??[],w=>[str(w.id),str(w.checkedAt??''),w.minutes??'-',w.usedPercent,str(w.scope),str(w.resetsAt??'')]),
      ...list(i.models??[],m=>[str(m.id),str(m.resolvedModel),...list(m.efforts??[],e=>str(e.value))])])
  ].join(' ');
}
const body=d=>optional(d,r=>[...strings(r.delegationIds),...strings(r.childIds),str(r.text),r.chars]);
const refused=new Set();
async function expected(c) {
  let call;
  const read=(kind,id)=>{
    call=[kind,id];
    if(c.read===1) return Promise.reject(new Error('read failed'));
    return c.read===2?new Promise(()=>{}):Promise.resolve({});
  };
  const engine=c.turn?.execution?.engine??'codex',account=c.account??undefined;
  const info=(e,a)=>{assert.deepEqual([e,a],[engine,account]);return c.info;};
  delay=undefined;
  const reset=await api.recoveryResetAt({accountLimits:a=>read(1,a),engineLimits:e=>read(0,e),info},engine,account);
  assert.equal(pending,undefined);
  assert.equal(call[1],call[0]?account:engine);
  const out=[call[0],delay,reset??'-'];
  const fill=items=>items.map(t=>({...t,delivery:c.details.get(t.id)}));
  try {
    out.push(...body(api.chainDelivery(c.session,{id:c.end},c.chain,fill)));
  } catch(e) {
    assert(e instanceof wire.WireError);
    out.push(e.i18n.key);
  }
  const check=(ok,key)=>{if(!ok) throw new Error(key);};
  try {
    const p=api.planAccountContinue({
      assertIdle:()=>check(c.idle,'busy'),assertPickable:a=>{assert.equal(a,account);check(c.pickable,'pick');},
      assertTargetReady:(e,a)=>{info(e,a);check(c.ready,'target');},infoOf:info,
      creditUseOf:(e,a)=>{info(e,a);return c.credit;},fill,chainOf:t=>{assert.equal(t,c.turn);return c.chain;}
    },c.session,c.turn,c.account);
    assert.equal(p.turn,c.turn);
    assert.deepEqual({...p.chain,deliverySlot:undefined},{...c.chain,deliverySlot:undefined});
    out.push(1,str(p.turn.id),str(p.to.engine),str(p.to.model),str(p.to.account),str(p.chain.deliverySlot),str(p.effort),...body(p.redeliver));
  } catch(e) {
    if(e instanceof wire.WireError) {
      refused.add(c.lang+e.i18n.key);
      out.push(0,str(e.i18n.key),str(e.i18n.args?.effort),str(e.message),str(wire.wireLocal(e.i18n,e.message,c.lang)));
    } else {
      assert(['busy','pick','target'].includes(e.message),String(e.stack));
      refused.add(c.lang+e.message);
      out.push(0,str(e.message),'-','s','s');
    }
  }
  return out.join(' ');
}
const rows=[],answers=[];
for(const c of cases()) {
  rows.push(inputs(c));
  answers.push(await expected(c));
}
assert.equal(refused.size,18);
writeFileSync('work/inputs',rows.join('\n')+'\n');
writeFileSync('work/oracle',answers.join('\n')+'\n');
console.log(rows.length,'cases,',refused.size,'localized refusal paths');
