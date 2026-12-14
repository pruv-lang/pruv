// Load the pinned sources directly, resolving their extensionless local imports.
import {registerHooks,stripTypeScriptTypes} from 'node:module';
import {readFileSync,existsSync,realpathSync} from 'node:fs';
import {resolve} from 'node:path';
import {pathToFileURL} from 'node:url';
const src = pathToFileURL(realpathSync(resolve(process.argv[2],'src'))+'/').href;
registerHooks({
  resolve(name,ctx,next) {
    if (ctx.parentURL?.startsWith(src) && name.startsWith('.')) {
      const url = new URL(name.replace(/\.js$/,''),ctx.parentURL);
      if(existsSync(new URL(url+'.ts'))) return {url:url+'.ts',shortCircuit:true};
      if(existsSync(new URL(url+'/index.ts'))) return {url:url+'/index.ts',shortCircuit:true};
    }
    return next(name,ctx);
  },
  load(url,ctx,next) {
    if(url.startsWith(src)&&url.endsWith('.ts')) return {shortCircuit:true,format:'module',source:stripTypeScriptTypes(readFileSync(new URL(url),'utf8'))};
    return next(url,ctx);
  }
});
process.env.LAIR_NEXT_PACKAGED='1';
const load = name=>import(src+name+'.ts');
const api=await load('backend/role-policy-resolve');
const core=await load('logic/role-policy-core');
const start=await load('logic/start-pick');
const {ROLE_IDS}=await load('shared/role-policy');
const {ENGINE_IDS,ENGINE_LABELS}=await load('shared/contracts');

import * as g from './generator.mjs';
Date.now=()=>g.now;
const row=(key,fn,args,expected)=>console.log(JSON.stringify([fn+'/'+key,fn,args,expected]));
const pairs=rows=>Object.fromEntries(rows.map(({engine,account})=>[engine,account||null]));
const assignments=obj=>Object.entries(obj??{}).map(([engine,account])=>({engine,account}));
const target=t=>t && ({engine:t.engine,model:t.model,effort:t.effort,speed:t.speed,account:t.account});
const language=en=>en?'en':'ko';
const iso=ms=>ms===-1?'invalid':ms?new Date(ms).toISOString():undefined;
const layers=list=>Object.fromEntries(list.map(l=>[l.source,{roles:l.roles,rules:l.rules}]));
const flag=v=>v==null?-1:Number(v);
function layer(l) {
  const r=l.rules;
  return {source:l.source,roles:Object.entries(l.roles).map(([role,e])=>({
    role,usage:e.use,replace:e.targets!==undefined,targets:e.targets,has_first:e.first!==undefined,first:e.first,
    has_second:e.second!==undefined,second:e.second})),
    rules:{frequency:r.frequency,rounds:r.reviewRounds??-1,notes:r.notes,has_notes:r.notes!==undefined,
      write:flag(r.allowWrite),applies:flag(r.mainApplies),allowed:Array.isArray(r.allowedTargets)?'list':r.allowedTargets,
      matchers:Array.isArray(r.allowedTargets)?r.allowedTargets:[],fallback:flag(r.startFallback),
      accounts:assignments(r.delegationAccounts),has_accounts:r.delegationAccounts!==undefined}};
}
function policy(p) {
  const r=p.rules,s=p.ruleSources;
  if (r.startFallback!==undefined || s.startFallback!=='app') throw Error('unexpected base rule');
  return {active:p.active,roles:ROLE_IDS.map(role=>({role,usage:p.roles[role].use,source:p.roles[role].useSource,slots:p.roles[role].targets})),
    frequency:r.frequency,frequency_source:s.frequency,rounds:r.reviewRounds,rounds_source:s.reviewRounds,
    write:r.allowWrite,write_source:s.allowWrite,applies:r.mainApplies,applies_source:s.mainApplies,
    notes:r.notes,notes_source:s.notes,allowed:r.allowedTargets==='all'?'all':'list',allowed_source:s.allowedTargets,
    matchers:r.allowedTargets==='all'?[]:r.allowedTargets,accounts_source:s.delegationAccounts,
    accounts:ENGINE_IDS.filter(k=>Object.hasOwn(r.delegationAccounts,k)).map(engine=>({engine,account:r.delegationAccounts[engine],source:p.accountSources[engine]}))};
}
const wire=w=>w&&({key:w.key,name:w.args?.name,blocked:w.args?.blocked,blocked_en:w.args?.blockedEn,speed:w.args?.speed,engine:w.args?.engine,field:w.args?.key});
const toWire=w=>w&&({key:w.key,...(w.name?{args:{name:w.name}}:w.engine?{args:{engine:w.engine}}:{})});
const choice=c=>c&&({engine:c.engine,from_id:c.fromAccount?.id,from_name:c.fromAccount?.name,to_id:c.toAccount?.id,
  to_name:c.toAccount?.name,reason:c.reason,scope:c.scope,credit:c.credit,to_engine:c.toEngine,to_model:c.toModel});
const selection=s=>s&&({target:target(s),index:s.index,source:s.policySource,fallback:s.fallback,wire:wire(s.fallbackI18n),choice:choice(s.startChoice)});
function decision(d) {
  const s=d.selected;
  return {selected:selection(s),by:s?.resolved?.by,role:s?.listRole,filled:s?.resolved?.filled,writes:s?.writeTargets?.map(selection),
    error:d.error,wire:wire(d.errorI18n),code:d.errorCode};
}
function model(m) {
  return {id:m.id,label:m.label,resolvedModel:m.resolved||undefined,defaultEffort:m.base||undefined,
    labelI18n:m.label_key?{key:m.label_key,args:{name:m.named}}:undefined,
    efforts:m.has_efforts?m.efforts.map(value=>({value,label:value})):undefined,speeds:m.has_speeds?m.speeds.map(id=>({id,label:id})):undefined};
}
function info(a) {
  return {state:a.state,limitResetsAt:iso(a.reset),models:a.has_models?a.models.map(model):undefined,
    limits:{windows:a.windows.map(w=>({id:w.id,scope:w.scope||undefined,checkedAt:iso(w.checked),resetsAt:iso(w.reset),minutes:w.minutes,usedPercent:w.used})),
      checkedAt:iso(g.now),credits:{unlimited:a.unlimited,hasCredits:a.credits,balance:'1'}}};
}
const candidate=c=>({account:c.account||undefined,preferred:c.preferred,creditUse:c.credit,metered:c.metered,name:c.name,unusable:c.unusable,info:info(c.info)});
const enabled=ctx=>Object.fromEntries(ctx.engines.map(e=>[e.id,e.enabled]));
function context(ctx) {
  const engines={},infos={},accounts={},table={};
  for(const e of ctx.engines) {
    engines[e.id]={runWorker:e.worker?()=>{throw Error('no worker')}:undefined,capabilities:{workerModes:e.modes},defaultModel:e.base};
    infos[e.id]=info(e.login.info);
    table[e.id]=e;
  }
  for(const a of ctx.accounts) accounts[a.id]={engine:a.engine,name:a.name,info:info(a.info),blocked:a.blocked,blockedI18n:toWire(a.wire),creditUse:a.credit};
  return {engines,info:infos,accounts:id=>accounts[id],main:ctx.main,installing:id=>table[id].installing,
    engineLoginBlocked:id=>table[id].login.blocked?{text:table[id].login.blocked,i18n:toWire(table[id].login.wire)}:undefined,
    defaultCreditUse:id=>table[id].login.credit,noCredits:ctx.no_credits,delegationAccounts:pairs(ctx.representatives),
    forEachRunning:add=>ctx.running.forEach(r=>add(r.engine,r.account||undefined)),startFallbackOrder:ctx.order,
    candidates:ctx.candidates?id=>table[id].candidates.map(candidate):undefined};
}
for(const role of ROLE_IDS) {
  row(role,'app_use',[role],core.appUse(role));
  row(role,'role_default_mode',[role],api.roleDefaultMode(role));
}
for(const mode of g.modes) row(mode,'mode_default_role',[mode],api.modeDefaultRole(mode));
for(const [name,list] of g.policyCases(ROLE_IDS,ENGINE_IDS)) {
  row(name,'resolve_policy',[list.map(layer),ROLE_IDS,ENGINE_IDS],policy(core.resolvePolicy(layers(list))));
}
for(const [i,m] of [{engine:'claude'},{engine:'codex'},g.target(),g.target({model:'different'}),g.target({effort:'high'}),g.target({effort:'low'}),
  g.target({account:'default'}),g.target({account:'a'}),g.target({effort:'high',account:'default'})].entries()) {
  const t=g.target({effort:'high',speed:'fast'});
  row(i,'matches_target',[m,t],api.matchesTarget(m,t));
  for(const source of ['session','project','global']) {
    const p=core.resolvePolicy({[source]:{roles:{},rules:{allowedTargets:[m]}}});
    row(i+source,'target_allowed',[policy(p),t],api.targetAllowed(p,t));
    for(const en of [false,true]) row(i+source+en,'allowed_targets_error',[policy(p),t,g.context(),en],api.allowedTargetsError(p,t,language(en)));
  }
}
for(const account of [undefined,'default','a']) row(String(account),'account_key',[account],api.accountKey({account}));
for(const account of [undefined,'default','a']) for(const rep of [undefined,'default','b',null]) for(const engine of ['codex','claude']) {
  const t=g.target({account}),main={engine,account:'c'},reps={codex:rep};
  row([account,rep===null?'null':rep,engine].join('-'),'target_account_id',[t,main,assignments(reps)],api.targetAccountId(t,main,reps));
}
const field=(value,key='')=>({key,kind:value===undefined?'missing':typeof value==='string'?'text':'invalid',value:typeof value==='string'?value:''});
const engines=ENGINE_IDS.map(id=>g.engine(id,ENGINE_LABELS[id],{enabled:id!=='grok'}));
const table=enabled({engines});
for(const en of [false,true]) {
  const lang=language(en);
  for(const [i,x] of [undefined,null,42,[],true,{}, {engine:undefined},{unknown:null},{['한🌿'.repeat(15)]:1},
    {speed:[]},{model:'a'.repeat(201)},{model:'🌿'.repeat(100)},{engine:'존재하지 않음'},{engine:'x'.repeat(50)},
    {account:' \t \r '},{engine:' codex ',model:'  모형🚀 ',speed:'fast',effort:'low',account:'default'},...ENGINE_IDS.map(engine=>({engine})),
    {['x'.repeat(39)+'🌿']:1},{engine:'x'.repeat(39)+'🌿'}].entries()) {
    const kind=x===undefined?'missing':x&&typeof x==='object'&&!Array.isArray(x)?'object':'invalid';
    const r=api.parseDelegateTarget(x,lang,table);
    row(en+'-'+i,'parse_target',[kind,kind==='object'?Object.entries(x).map(([k,v])=>field(v,k)):[],engines,en],
      {target:r.target,error:r.error,wire:wire(r.errorI18n),code:r.errorCode});
  }
  for(const [i,[a,b]] of [[undefined,undefined],['',' '],['a','b'],['a',' a '],['\ufeff  한글 🌿　',undefined],[undefined,'legacy'],[false,''],['',null],['\u0085',undefined]].entries())
    row(en+'-'+i,'parse_folder',[field(a),field(b),en],api.parseDelegateFolder(a,b,lang));
}
// The project suite exercises Darwin path comparison on every judge host.
const platform = Object.getOwnPropertyDescriptor(process,'platform');
Object.defineProperty(process,'platform',{value:'darwin'});
const projects=[{id:'root',path:'/',fallback:-1},{id:'one',path:'/work',fallback:0},{id:'two',path:'/work/한글',fallback:1},
  {id:'equal',path:'/work/한글/.',fallback:0},{id:'blank',path:'',fallback:-1}];
const rolePolicy=f=>({roles:{},rules:{startFallback:f<0?undefined:!!f}});
const map=new Map(projects.map(p=>[p.id,{id:p.id,path:p.path,rolePolicy:rolePolicy(p.fallback)}]));
for(const [i,[project,path]] of [['',''],['','/work'],['','/work/한글'],['','/work/한글/dir'],['','/work2'],['','/work/한글/../x'],['one','/work/한글'],['gone','/work'],['blank','']].entries()) {
  const session={projectId:project,projectPath:path};
  const result=api.policyProject(session,map);
  row(i,'policy_project',[{project,path,fallback:-1},projects],projects.findIndex(p=>p.id===result?.id));
  for(const fallback of [-1,0,1]) for(const order of [[],[g.target()]]) {
    const recovery={startFallback:true,order};
    row([i,fallback,order.length].join('-'),'start_fallback_order',[{project,path,fallback,recovery:true,order},projects],
      !!api.startFallbackOrder(recovery,{...session,rolePolicy:rolePolicy(fallback)},map));
  }
}
// The session and project each supply the decomposed spelling in one case.
for(const [name,path,root] of [['session','/work/한글/sub','/work/한글'],['root','/work/café/./sub','/work/cafe\u0301']]) {
  const rows=[projects[1],{...projects[2],path:root}];
  const result=api.policyProject({projectPath:path},new Map(rows.map(p=>[p.id,p])));
  row('nfc-'+name,'policy_project',[{project:'',path,fallback:-1},rows],rows.findIndex(p=>p.id===result?.id));
}
Object.defineProperty(process,'platform',platform);
for(const engine of ['claude','codex']) {
  const models=['opus','sonnet','haiku','exact','exact[1m]'].map(id=>g.model({id,resolved:'r-'+id})),ts=models.map(model);
  for(const id of ['opus','r-opus','r-opus[1M]','claude-sonnet-5-5','claude-opus-4-5[1m]','claude-haiku-4','claude-haiku-1--2','claude-opus-','claude-opus-4-','exact[1m]','exact[1M]','한글','']) {
    if(engine==='claude') row(id,'listed_model',[models,id],ts.indexOf(api.listedModel(ts,id)));
    row(engine+id,'engine_listed_model',[engine,models,id],ts.indexOf(api.engineListedModel(engine,ts,id)));
  }
}
for(const [name,t,c] of g.readinessCases()) {
  const ready=api.targetReadiness(t,'research',context(c)),r=ready.reasonCode;
  const check={target:ready.target,known:ready.modelsKnown,reason:r?.code,name:r?.name,blocked:r?.blocked,whole:!!r?.wholeI18n,wire:wire(r?.blockedI18n??r?.wholeI18n),speed:r?.speed};
  row(name,'target_readiness',[t,'research',c],check);
  if(r) {
    row(name,'reason_wire',[check],wire(api.reasonWire(r)));
    for(const en of [true,false]) row(name+en,'reason_label',[check,en],en?api.reasonText(r,'en'):ready.reason);
  }
}
for(const [name,candidates,extra] of g.picks()) for(const available of [false,true]) {
  const input={engine:'codex',model:'gpt-6',credits:true,single:false,now:g.now,...extra};
  const params={engine:input.engine,model:{id:input.model},effort:input.effort,speed:input.speed,creditsAllowed:input.credits,
    checkSingleLimit:input.single,now:g.now,candidates:candidates.map(candidate)};
  const pick=available?start.pickAvailableStartAccount(params):start.pickStartAccount(params);
  row(name+available,'pick_start_account',[input,candidates,available],{found:!!pick,account:pick?.account,switched:!!pick?.switched,
    previous:pick?.switched?.fromAccount,reason:pick?.switched?.reason??pick?.blockedBy?.reason,scope:pick?.switched?.scope??pick?.blockedBy?.scope,
    credit:pick?.credit||pick?.switched?.credit,blocked:pick?.blocked,reset:pick?.resetAt?Date.parse(pick.resetAt):0});
}
for(const [name,q,list,c] of [...g.resolutions(ROLE_IDS),...g.mixedCases(192)]) {
  const p=core.resolvePolicy(layers(list)),ctx=context(c),plain=policy(p);
  for(const en of [false,true]) {
    const result=api.resolveDelegationTarget({target:q.target,role:q.role||undefined,mode:q.mode,policy:p,context:ctx,main:q.main,language:language(en),
      engineEnabled:enabled(c),writeAttempts:q.attempts,startFallbackOrder:q.order},new Set(q.skip));
    if (!name.startsWith('mix-')) row(name+en,'resolve_layers',[{...q,en},list.map(layer),ROLE_IDS,ENGINE_IDS,c],decision(result));
    row(name+en,'resolve_delegation_target',[{...q,en},plain,c],decision(result));
  }
  if(q.role==='research' && !q.target) {
    const role=plain.roles[0],assigned=['a'];
    const picked=api.selectRoleTarget(p,'research',q.mode,ctx,'en',new Set(q.skip),new Set(assigned));
    row(name,'select_role_target',[role,q.mode,c,plain,true,q.skip,assigned],decision(picked));
    if(picked.selected) {
      const writes=api.spreadRoleTargets(p,'research',q.mode,ctx,'en',picked.selected,3);
      row(name,'spread_role_targets',[selection(picked.selected),3,role,q.mode,c,plain],writes.map(selection));
    }
  }
}

const full=g.context();
full.engines[0].login.info=g.info({reset:g.now+10000,windows:[g.windowOf(90,{scope:'GPT'})],credits:true,unlimited:true});
const complete=context(full);
complete.info.codex=g.fullInfo(complete.info.codex);
const fixed=g.target({account:'default',effort:'high',speed:'fast'});
const ready=api.targetReadiness(fixed,'research',complete);
row('full-envelope','target_readiness',[fixed,'research',full],{target:target(ready.target),known:ready.modelsKnown});
