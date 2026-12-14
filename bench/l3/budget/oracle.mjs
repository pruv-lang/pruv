// Only the archived TypeScript defines the expected results. UUID, timer and
// session services are deterministic dependencies. No real timers run here.
import {readFileSync,writeFileSync} from 'node:fs';
import {stripTypeScriptTypes} from 'node:module';
import {join} from 'node:path';
import {sessions,cards,settings,counters,all} from './generator.mjs';
const src=p=>readFileSync(join(process.argv[2],'src',p+'.ts'),'utf8');
const engine=src('shared/engine-text').match(/export function engineText<T>[^]*?\n}/)[0];
const code=[src('shared/schedule-lists'),src('shared/request-budget'),engine,
  src('backend/request-budget'),src('logic/budget-display')].join('\n')
  .replace(/^import .*;$/gm,'').replace(/^export \{ BUDGET_SIZES \};$/m,'').replace(/^export /gm,'');
let now=0,uuid=0;
const api=new Function('randomUUID','setTimeout','clearTimeout',
  stripTypeScriptTypes(code.replace('constructor(private readonly deps: RequestBudgetDeps) {}','constructor(deps) {this.deps=deps;}'))+
  '\nreturn {RequestBudgets,budgetDisplayParts,budgetDefaultSize,budgetUnitOf,limitText,refusal,continueText,refusalWire,cardMissing,BUDGET_PRESETS,BUDGET_UNIT_MIN,BUDGET_UNIT_MAX,AUTO_CONTINUE_MAX}')(
    ()=>String(uuid),(fn,delay)=>({deadline:now+delay}),()=>{});
const encode=s=>Buffer.from(typeof s==='string'?s:'').toString('hex');
const cap=s=>s?s[0].toUpperCase()+s.slice(1):'-';
const opt=x=>x??'-';
const iso=t=>new Date(t).toISOString();
const number=s=>s?Date.parse(s):'-';
const row=a=>a.flat(Infinity).map(opt).join('\t');
const fields=['timeMinutes','delegations','commands','reviews','checks'];
const limits=a=>a&&Object.fromEntries(fields.map((k,i)=>[k,a[i]]));
const counts=b=>fields.map(k=>b[k]);
const input=[],expected=[];
function emit(i,o){input.push(row(i));expected.push(row(o));}
function make(unit){
  const owner={id:'1'},calls=[];
  const dep={now:()=>now,unit:()=>api.budgetUnitOf(limits(settings[unit])),findSession:id=>id==='1'?owner:undefined,
    isQuiet:()=>event.quiet,runningDelegationIds:()=>['71','72'],
    releaseHeld:()=>{calls.push('Release');return event.released},
    queueContinue:(s,id,reason,wake)=>calls.push(wake?'Wake':'Queue'+cap(reason)),
    carryHeld:(s,id)=>calls.push('CarryHeld'+id),stopDelegation:(s,id)=>calls.push('StopDelegation'+id)};
  for(const key of ['cancelRecovery','stopMain','stopAttachedTurns','holdQueued','save','changed','announce','dropHeld'])
    dep[key]=()=>calls.push(cap(key));
  return {owner,calls,app:new api.RequestBudgets(dep)};
}
function show(b,full){
  const d=api.budgetDisplayParts(b,full,now);
  return [d.parts,d.hints].map(ps=>ps.map(p=>[cap(p.kind),p.used,opt(p.limit)].join(':')).join(','));
}
function snap(app,owner,ref,status,calls){
  const b=owner.budget;
  const out=[status,calls.join(','),calls.includes('Announce')?b.halt.stoppedDelegationIds.join(','):'',app.isHalted(ref),app.hasCard(ref),cap(b?.state??'missing')];
  if(!b)return out;
  const a=b.autoContinue;
  const end={'user-end':'UserEnd',quiet:'Quiet','user-message':'UserMessage'};
  return [...out,b.id,number(b.openedAt),cap(b.origin),!!b.unlimited,counts(b.limits),
    ['activeMs',...fields.slice(1),'tools','failures','retries'].map(k=>b.used[k]),
    number(b.activeSince),app.clocks.get(b.id)?.since,app.clocks.get(b.id)?.timer?.deadline,cap(b.halt?.reason),number(b.halt?.at),
    end[b.ended?.how],number(b.ended?.at),b.follows,!!b.card,b.card?.state==='working'?b.card.by?.sessionId:undefined,
    a?[a.sessionId,a.userTurnId||0,a.count,a.lastFrom,!!a.stopped]:['-'],show(b,false),show(b,true)];
}
let event;
for(const [unit,sequence] of sessions()){
  const {owner,calls,app}=make(unit);
  let runs={};
  now=1700000000000;
  for(const [i,e] of sequence.entries()){
    event=e;calls.length=0;now+=e.dt??10;uuid++;
    if(e.legacy)owner.budget={id:'9',openedAt:iso(4),origin:'user',state:e.legacy,
      limits:limits(settings[2]),used:{activeMs:61000,...all,tools:2,failures:3},activeSince:iso(5)};
    const ref={sessionId:e.stale==='target'?'3':'1',budgetId:e.stale==='budget'?'-1':owner.budget?.id??'0'};
    const origin=e.origin??'user',actor=String(e.actor??1),q=e.what??{};
    const record=e.record&&{sessionId:String(e.record[0]),userTurnId:String(e.record[1]),
      count:e.record[2],lastFrom:String(e.record[3]),...(e.record[4]?{stopped:true}:{})};
    if(e.runs)runs=e.runs;
    const trace=Object.entries(runs);
    const args=['S',i===0,cap(e.legacy??'missing'),e.op,unit,now,uuid,ref.sessionId,ref.budgetId,cap(origin),e.size,
      Object.keys(all).map(k=>q[k]??0),cap(e.reason??'time'),!!e.quiet,!!e.released,actor,
      e.record??['-'],!!e.changed,trace.length,trace.map(([k,v])=>[encode(k),v]),
      e.history?.length??0,(e.history??[]).map(encode),encode(e.key),e.change??'-',!!e.waiting,e.turn??1,!!e.forget];
    let status='Ok';
    const yes=v=>{if(!v)status='No'};
    switch(e.op){
      case 'Attach':app.attach(owner,origin,e.size);break;
      case 'Replace':app.replaceForUserMessage(owner,e.size,origin);break;
      case 'Charge':{const v=app.charge(ref,q);if(!v.ok)status='Refused'+cap(v.reason);break;}
      case 'Halt':app.halt(ref,e.reason);break;
      case 'Failure':app.noteFailure(ref);break;
      case 'Tool':if(e.forget)app.forgetTurn('1');app.noteTool(ref,String(e.turn??1),e.key);break;
      case 'Raise':yes(app.raise(ref,e.size));break;
      case 'Extend':case 'Finish':{
        const v=app.decide(ref.sessionId,ref.budgetId,e.op==='Extend'?'extend':'end',e.size);
        if(!v.ok)status=v.code==='not-found'?'NotFound':'NotHalted';break;
      }
      case 'Close':yes(app.maybeClose(owner));break;
      case 'Reopen':yes(app.reopen(ref));break;
      case 'Refresh':
        if(e.change==='Start')app.runStarted(ref,e.key);
        if(e.change==='Wait')app.runWaiting(ref,e.key,e.waiting);
        if(e.change==='End')app.runEnded(ref,e.key);
        break;
      case 'Fire':app.fire(ref);break;
      case 'RecordAuto':yes(app.recordAutoContinue(ref,record));break;
      case 'StopAuto':app.stopAutoContinue(actor,ref);break;
      case 'ClearAuto':app.clearAutoContinue(ref);break;
      case 'SetCard':yes(app.setCard(ref,{deliverable:'x',done:['y'],state:'working'},'en',{sessionId:actor,turnId:'9'}).ok);break;
      case 'Boot':app.bootRestore(owner);break;
      case 'Forget':app.forgetSession('1');break;
      case 'Dispose':app.dispose();break;
      default:throw new Error(e.op);
    }
    if(['Boot','Forget','Dispose'].includes(e.op))runs={};
    emit(args,snap(app,owner,ref,status,calls));
  }
}
const field=(v,ok)=>v===undefined?'Absent':ok?'Present':'Invalid';
const strings=v=>Array.isArray(v)?v.map(encode):[];
for(const lang of ['ko','en']){
  for(const [state,c,by] of cards()){
    const {app,calls,owner}=make(2);
    now=1770000000012;uuid=1;
    const ref={sessionId:'1',budgetId:'1'};
    if(state!=='missing'){app.attach(owner,'user');owner.budget.state=state;}
    calls.length=0;
    const t=c.targets,items=Array.isArray(c.verify)?c.verify:[];
    const done=strings(c.done),conflicts=strings(c.conflicts);
    const args=['C',cap(lang),cap(state),by,encode(c.deliverable),done.length,done,
      field(t,t&&typeof t==='object'&&!Array.isArray(t)),['confirmed','candidate','unknown'].map(k=>typeof t?.[k]==='number'?t[k]:'-'),
      field(t?.note,typeof t?.note==='string'),encode(t?.note),field(c.verify,Array.isArray(c.verify)),items.length,
      items.map(v=>[encode(v?.label),encode(v?.status)]),field(c.conflicts,Array.isArray(c.conflicts)),conflicts.length,conflicts,
      field(c.state,typeof c.state==='string'),encode(c.state)];
    const res=app.setCard(ref,c,lang,by?{sessionId:'2',turnId:'7'}:undefined);
    const out=[calls.join(',')];
    if(res.ok){
      const v=res.budget.card;
      out.push('Ok',encode(v.deliverable),v.done.length,strings(v.done),
        v.targets?[v.targets.confirmed,v.targets.candidate,v.targets.unknown,v.targets.note===undefined?'-':encode(v.targets.note)]:['-'],
        v.verify?.length,v.verify?.map(x=>[encode(x.label),encode(x.status)])??[],
        v.conflicts?.length,strings(v.conflicts),v.state,v.by?.sessionId,v.by?.turnId,number(v.updatedAt),
        v.state==='working'?v.by?.sessionId:undefined);
    }else out.push('Error',encode(res.error));
    emit(args,out);
  }
  for(const counter of counters)for(const unlimited of [false,true])for(const n of [0,1,59999,60000,99999999,9007199254740000]){
    const b={used:{activeMs:n,delegations:7,commands:8,reviews:9,checks:10},limits:limits(settings[3]),unlimited};
    const w=api.refusalWire(counter,b);
    emit(['T',cap(lang),cap(counter),unlimited,n],[w.key,w.args.used,w.args.limit,
      ...[api.limitText(b,n,lang),api.refusal(counter,b,lang),api.continueText(counter,b,lang),api.cardMissing(lang)].map(encode)]);
  }
}
for(const [i,v] of settings.entries()){
  const unit=api.budgetUnitOf(limits(v));
  emit(['U',i],[counts(unit),!!unit.defaultUnlimited,api.budgetDefaultSize(unit),api.budgetDefaultSize(undefined)]);
}
emit(['P'],[api.BUDGET_PRESETS.map(p=>[p.id,counts(p.limits)]),counts(api.BUDGET_UNIT_MIN),counts(api.BUDGET_UNIT_MAX),api.AUTO_CONTINUE_MAX]);
writeFileSync('work/input',input.join('\n')+'\n');
writeFileSync('work/expected',expected.join('\n')+'\n');
