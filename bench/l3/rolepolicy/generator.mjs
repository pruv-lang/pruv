// All identifiers, names, limits, and policy layers are synthetic.
export const now = Date.UTC(2026,10,5,14,20);
export const modes = ['research','write','generate','check'];
export const target = (extra={}) => ({engine:'codex',model:'gpt-6',...extra});
export const model = (extra={}) => ({
  id:'gpt-6', resolved:'gpt-6-2026', label:'GPT 6 한글', label_key:'wireEngine.model.defaultNamed',
  named:'GPT 6',base:'high',efforts:['low','high'],speeds:['priority','fast'],has_efforts:true,has_speeds:true,...extra
});
export const windowOf = (used,extra={}) => ({
  id:'five_hour',scope:'',checked:now-1000,reset:now+3600000,minutes:300,used,...extra
});
export const info = (extra={}) => ({
  state:'ready',reset:0,models:[model()],has_models:true,windows:[windowOf(20)],credits:false,unlimited:false,...extra
});
export const account = (id,extra={}) => ({
  id,engine:'codex',name:id?'가상 계정 '+id:'',blocked:'',credit:false,info:info(),...extra
});
export const candidate = (id,extra={}) => ({
  account:id,name:id?'가상 계정 '+id:'Engine sign-in',preferred:false,unusable:false,metered:false,credit:false,info:info(),...extra
});
export const engine = (id,label,extra={}) => ({
  id,label,enabled:true,worker:true,modes,base:'gpt-6',installing:false,login:account('',{engine:id}),candidates:[],...extra
});
export function context(extra={}) {
  return {engines:[engine('codex','Codex'),engine('claude','Claude'),engine('grok','Grok')],
    accounts:[account('a'),account('b'),account('c',{engine:'claude'})],main:target({account:'a',speed:'fast',effort:'high'}),
    representatives:[],running:[],candidates:false,no_credits:false,order:[],now,...extra};
}
export function withCandidates(ctx) {
  ctx.candidates=true;
  for(const e of ctx.engines) e.candidates=[e.login,...ctx.accounts.filter(a=>a.engine===e.id)]
    .map(a=>candidate(a.id,{info:a.info,credit:a.credit,unusable:!!a.blocked}));
  return ctx;
}
export const request = (extra={}) => ({mode:'research',role:'research',main:target({account:'a',speed:'fast',effort:'high'}),
  explicit:!!extra.target,en:true,attempts:1,skip:[],order:[],...extra});
export const layer = (source,roles={},rules={}) => ({source,roles,rules});
export const list = (targets,rules={},role='research') => [layer('session',{[role]:{use:'delegate',targets}},rules)];
export const limited = (extra={}) => info({state:'usage-limit',reset:now+7200000,...extra});
export function* policyCases(roles,engines) {
  const all=Object.fromEntries(roles.map((r,i)=>[r,{use:['delegate','main','off'][i%3],
    targets:[target({engine:engines[i],effort:'high',speed:'fast',account:'a'}),target(),target({account:'b'})]}]));
  const full={frequency:'high',reviewRounds:2,allowWrite:false,mainApplies:true,notes:'검토 🌿\n'+'long'.repeat(450),
    delegationAccounts:{codex:'a',claude:'default',grok:null},allowedTargets:[target({account:'default',effort:'high'}),{engine:'claude'}],startFallback:true};
  yield ['empty',[]];
  yield ['accounts',[layer('global',{}, {delegationAccounts:{codex:'a'}})]];
  yield ['all',[layer('global',all,full)]];
  yield ['layers',[layer('global',all,full),layer('project',{research:{first:null},design:{second:target()},implement:{targets:null}},
    {notes:'',delegationAccounts:{claude:'c',codex:null},allowWrite:true,allowedTargets:[]}),
    layer('session',{research:{second:target({model:'새 모델'})},design:{first:target(),use:'main'},verify:{targets:[],first:target()}},
    {allowedTargets:'all',reviewRounds:0,mainApplies:false,frequency:'low',delegationAccounts:{grok:'default'}})]];
  yield ['old',[layer('project',{docs:{second:target()},review:{first:null},research:{first:target(),second:target({account:'b'})}}),
    layer('session',{research:{first:null},docs:{use:'delegate'},review:{second:target()}})]];
  yield ['old-reset',[layer('global',{research:{second:target()}}),...list([target({model:'new'})])]];
  yield ['accounts-fallback',[layer('session',{}, {startFallback:false,delegationAccounts:{}})]];
}
export function* readinessCases() {
  for(const [name,changes] of Object.entries({
    normal:{},checking:{state:'checking'},unknown:{state:'unknown'},missing:{state:'missing'},unsupported:{state:'unsupported-version'},
    login:{state:'login-required'},usage:{state:'usage-limit'},past:{state:'usage-limit',reset:now-1},
    unlisted:{models:[model({id:'other'})]},empty:{models:[]},unknownModels:{has_models:false,models:[]},
    request:{windows:[windowOf(100,{id:'grok-free'})]},expired:{state:'usage-limit',windows:[windowOf(100,{id:'grok-free',checked:now-86400000})]},
    credit:{state:'usage-limit',credits:true},unlimited:{state:'usage-limit',unlimited:true},
  })) for(const id of ['default','a']) {
    const ctx=context();
    const a=id==='a'?ctx.accounts[0]:ctx.engines[0].login;
    a.info=info(changes);
    a.credit=!!(changes.credits||changes.unlimited);
    yield [name+'-'+id,target({account:id,effort:'high'}),ctx];
    if(a.credit) yield [name+'-no-'+id,target({account:id}),{...ctx,no_credits:true}];
  }
  for(const [name,props] of Object.entries({install:{installing:true},worker:{worker:false},mode:{modes:['write']}})) {
    const ctx=context();
    Object.assign(ctx.engines[0],props);
    yield [name,target(),ctx];
  }
  for(const id of ['c','gone']) yield ['bad-'+id,target({account:id}),context()];
  for(const id of ['default','a']) yield ['speed-'+id,target({account:id,speed:'turbo'}),context()];
  yield ['remove-effort',target({effort:'impossible'}),context()];
  yield ['all-fields',target({effort:'high',account:'a',speed:'priority'}),context()];
  for(const [name,wire] of Object.entries({plain:undefined,invalid:{key:'wireEngine.provider.invalidBlocked'},
    auth:{key:'wireEngine.account.authBlocked',name:'가상 계정 a'},long:{key:'wireEngine.account.authDeleting'}})) {
    const ctx=context();
    Object.assign(ctx.accounts[0],{blocked:'보류\r\n점검'+(name==='long'?'한'.repeat(2200):''),wire});
    yield ['blocked-'+name,target({account:'a'}),ctx];
  }
  const ctx=context();
  Object.assign(ctx.engines[0].login,{blocked:'삭제됨',wire:{key:'wireEngine.account.loginRemoved',engine:'Codex'}});
  yield ['removed',target({account:'default'}),ctx];
}
export function* picks() {
  const preferred=candidate('a',{preferred:true,info:limited()});
  const alt=candidate('b');
  const login=candidate('');
  yield ['empty',[]];
  yield ['single',[preferred]];
  yield ['single-check',[preferred],{single:true}];
  yield ['mine',[candidate('a',{preferred:true}),login]];
  yield ['busy',[{...preferred,unusable:true},login]];
  yield ['login',[preferred,alt,login]];
  yield ['room',[preferred,candidate('b',{info:info({windows:[windowOf(5.5)]})}),login]];
  yield ['excluded',[preferred,{...alt,metered:true}]];
  yield ['unknown-account',[preferred,candidate('b',{info:info({windows:[]})})]];
  yield ['credit',[preferred,candidate('b',{credit:true,info:limited({credits:true})})]];
  yield ['credit-preferred',[{...preferred,credit:true,info:limited({unlimited:true})},candidate('',{info:info({windows:[]})})]];
  yield ['no-model',[{...preferred,info:info({models:[]})},login]];
  yield ['no-effort',[{...preferred,info:info({models:[model({efforts:[]})]})},login],{effort:'high'}];
  yield ['no-speed',[{...preferred,info:info({models:[model({speeds:[]})]})},login],{speed:'fast'}];
  yield ['all',[preferred,candidate('b',{info:limited({reset:now+30000})})]];
  yield ['unknown-reset',[preferred,candidate('',{info:limited({reset:0})})]];
  yield ['request',[candidate('',{info:info({windows:[windowOf(100,{id:'grok-free'})]})})],{single:true}];
  for(const [name,win] of Object.entries({
    scope:{scope:'GPT-6'},label:{scope:'gpt 6'},other:{scope:'other'},stale:{reset:0,checked:now-1800001},
    fresh:{reset:0,checked:now-1800000},expired:{reset:now},unknown:{reset:0},future:{reset:now+1}
  })) yield [name,[candidate('a',{preferred:true,info:info({windows:[windowOf(100,win)]})}),alt]];
}
export function* resolutions(roles) {
  for(const role of roles) for(const usage of ['main','off','delegate']) {
    yield [role+'-'+usage,request({role}),[layer('global',{[role]:{use:usage}})],context()];
  }
  for(const mode of modes) yield ['default-'+mode,request({role:'',mode}),[],context()];
  const targets=['a','b','default'].map(account=>target({account,effort:'high',speed:'fast'}));
  const running=[{engine:'codex',account:'a'},{engine:'codex',account:'a'},{engine:'codex',account:'b'}];
  for(const skip of [[],[0],[0,1],[0,1,2]]) {
    yield ['write-'+skip.join('_'),request({mode:'write',attempts:4,skip}),list(targets),context({running})];
  }
  yield ['unpinned',request(),list(targets.map(t=>({...t,model:'default'}))),context({running,accounts:[account('a',{info:info({models:[model({id:'default'})]})}),account('b',{info:info({models:[model({id:'default'})]})})]})];
  for(const [name,t] of Object.entries({
    engine:{engine:'codex'},account:{account:'a'},other:{account:'c'},gone:{account:'no'},wrong:{engine:'claude',account:'a'},
    partial:{model:'gpt-6'},standard:{speed:'default'},speed:{speed:'warp'},effort:{effort:'xhigh'},missing:{model:'no'},fixed:{account:'default'},
    explicit:target({account:'a',effort:'low',speed:'fast'}),exact:target({account:'default',speed:'default'})
  })) yield ['given-'+name,request({target:t}),list(targets),context()];
  const off=context();off.engines[1].enabled=false;
  yield ['account-off',request({target:{account:'c'}}),[],off];
  const unavailable=context();unavailable.accounts[0].info=info({state:'login-required'});
  yield ['no-target',request(),[],unavailable];
  const noEffort=context();noEffort.accounts[0].info=info({models:[model({efforts:[],has_efforts:false})]});
  yield ['unknown-effort',request({target:{effort:'high'}}),[],noEffort];
  const first=context();first.engines[0].base='missing';
  yield ['first-model',request({target:{engine:'codex'}}),[],first];
  yield ['refused',request({target:{engine:'codex'}}),list([],{allowedTargets:[]}),context()];
  yield ['refused-auto',request(),list([],{allowedTargets:[]}),context()];
  yield ['not-allowed',request(),list(targets,{allowedTargets:[{engine:'codex',account:'b'}]}),context()];
  yield ['representative',request(),[],context({representatives:[{engine:'codex',account:'default'}]})];
  for(const [name,t,ctx] of readinessCases()) {
    yield ['rank-'+name,request(),list([t]),ctx];
    yield ['skip-'+name,request(),list([t,target({engine:'claude'})]),ctx];
    if (name==='blocked-long') {
      const split=structuredClone(ctx);
      // The account prefix and folded reason occupy 30 units before the padding.
      split.accounts[0].blocked='보류\r\n점검'+'한'.repeat(1869)+'🌿';
      yield ['skip-blocked-split',request(),list([t,target({engine:'claude'})]),split];
    }
  }
  const order=[target(),target({engine:'grok'}),target({engine:'claude',account:'c'})];
  for(const what of ['limited','model','options','speed','scoped','all','single','skip','fallback','alternate','auto','proof','disabled','pinned']) {
    const ctx=context();
    ctx.accounts[0].info=limited();
    if(what==='model')ctx.accounts[0].info=info({models:[model({id:'different'})]});
    if(what==='options')ctx.accounts[0].info=info({models:[model({efforts:['low']})]});
    if(what==='speed')ctx.accounts[0].info=info({models:[model({speeds:[]})]});
    if(what==='scoped')ctx.accounts[0].info=info({windows:[windowOf(100,{scope:'gpt-6'})]});
    if(['all','single','skip','fallback','alternate','auto','proof','disabled','pinned'].includes(what)){
      ctx.engines[0].login.info=limited({reset:now+100000});
      ctx.accounts[1].info=limited({reset:now+30000});
    }
    if(what==='disabled')ctx.engines[2].enabled=false;
    if(what==='alternate')ctx.engines[2].login.info=limited();
    if(what==='pinned')ctx.representatives=[{engine:'codex',account:'a'}];
    if(what==='proof')ctx.order=order;
    withCandidates(ctx);
    if(what==='single')ctx.engines[0].candidates=ctx.engines[0].candidates.slice(1,2);
    const q=request({mode:'write',attempts:2,order:['fallback','alternate','auto','skip','disabled','pinned'].includes(what)?order:[],skip:what==='skip'?[0]:[]});
    yield ['auto-'+what,q,what==='auto'?[]:list([target({effort:'high',speed:'fast'})]),ctx];
    yield ['direct-'+what,request({target:{engine:'codex',effort:'high',speed:'fast'}}),[],ctx];
  }
}

// Mixed states catch interactions between explicit options, permissions, and limits.
export function* mixedCases(count) {
  let seed=271828;
  function choose(...xs) {
    seed=(Math.imul(seed,1664525)+1013904223)>>>0;
    return xs[Math.floor(xs.length*seed/4294967296)];
  }
  for(let i=0;i<count;++i) {
    const ctx=context({no_credits:choose(true,false)});
    for(const a of [ctx.engines[0].login,...ctx.accounts.slice(0,2)]) {
      a.info=info({
        state:choose('ready','ready','ready','checking','usage-limit','usage-limit','login-required'),
        credits:choose(false,true),reset:choose(0,now-1,now+65000),
        windows:[windowOf(choose(0,70,100,100),{scope:choose('','gpt-6','other')})],
        models:choose([], [model()], [model({id:'other'})], [model({efforts:['low'],speeds:[]})])
      });
      a.credit=choose(true,false);
    }
    withCandidates(ctx);
    for(const c of ctx.engines[0].candidates) c.metered=choose(true,false,false,false);
    ctx.order=choose([], [target({engine:'claude'})]);
    const t=target({effort:choose('high',undefined),speed:choose('fast',undefined)});
    const allowedTargets=choose('all','all',[{engine:'codex',account:'a'},{engine:'claude'}],[{engine:'codex',account:'default'}]);
    const q=request({target:choose(undefined,undefined,t),role:'research'});
    yield ['mix-'+i,q,list(choose([t],[t,target({account:'b'})],[]),{allowedTargets}),ctx];
  }
}

// A complete EngineInfo envelope for the capability-only boundary. No UI,
// installation, account or login object here refers to a real resource.
export function fullInfo(snapshot) {
  const note={key:'wireEngine.account.authDeleting'};
  const path='/synthetic/engine';
  const checkedAt=new Date(now).toISOString();
  const mode={supported:true,reason:'fixture'};
  const login={state:'failed',input:'code',url:'https://example.invalid/',code:'synthetic',
    expiresAt:checkedAt,error:'fixture',errorI18n:note,failure:'expired'};
  const capabilities={images:true,approvals:true,steer:true,steerAttachments:true,stop:true,resume:true,
    sandbox:'read-only',compaction:true,summary:true,questions:true,worker:true,workerModes:modes,
    workerNote:'fixture',accounts:true,modes:{research:mode,plan:mode},web:{off:true,sites:'none'},rewind:'turn'};
  return {...snapshot,available:true,detail:'가상',detailI18n:note,logoutNote:'fixture',logoutNoteI18n:note,
    version:'1.0.0',versionFull:'1.0.0-test',channel:'alpha',minimumVersion:'0.9.0',
    account:{kind:'other',email:'fixture@example.invalid',plan:'fixture'},defaultModel:'gpt-6',capabilities,
    checkedAt,appLogin:true,loginCommand:'fixture',login,accounts:[],
    locate:{searched:path,searchedI18n:[note],lines:[path],linesI18n:[note],explicitUnusable:false,hideInstall:false,reveal:true},
    install:{jobId:'job',phase:'waiting',action:'update',waitingFor:1,waitingTerminals:2,tail:'fixture',tailI18n:note,tailBody:'fixture',tailNoteI18n:note},
    source:{kind:'official',label:'fixture',labelI18n:note,path,update:{by:'app',command:'fixture',selfUpdates:true}},
    latest:{version:'1.0.1',from:'fixture',fromI18n:note,checkedAt,problem:'fixture',problemI18n:note,newer:true,compare:'newer'},
    binaryPath:{path,from:'auto'},update:{ok:true,text:'fixture',textI18n:note,from:'0.9.0',to:'1.0.0',command:'fixture',code:'updated'},
    sandbox:{state:'unchecked',cause:'other',text:'fixture',textI18n:note,commands:['fixture']},
    models:snapshot.models.map(m=>({...m,note:'fixture',noteI18n:note,local:{providerId:'synthetic',kind:'ollama',context:4096},
      efforts:m.efforts.map(x=>({...x,description:'fixture'})),speeds:m.speeds.map(x=>({...x,description:'fixture',descriptionI18n:note}))})),
    limits:{...snapshot.limits,resetCredits:{available:1,earliestExpiresAt:checkedAt},attemptedAt:checkedAt,checking:false,error:'fixture',errorI18n:note,
      windows:snapshot.limits.windows.map(w=>({...w,label:'fixture',labelI18n:note,resetsText:'fixture'}))}
  };
}
