// The shared start-account fixture includes the full EngineInfo tree.
import {cases as starts, engines, states, now} from '../startaccount/generator.mjs';
export {now};
const info = starts().next().value.accounts[0].info;
const iso = delta => new Date(now+delta).toISOString();
const at = iso(0), wire = {key:'wireWork.recovery.sameAccount'};
const account = {id:'old',name:'계정'};
const execution = {engine:'codex',model:'opus',projectPath:'/fixture',approvalPolicy:'on-request',
  sandbox:'read-only',approval:'ask',account,engineLoginName:'기본',effort:'high',speed:'fast',mode:'plan',
  requestScoped:true,modeLimits:'limit',modeLimitsI18n:wire,folders:['/extra'],outputFolder:'/out',
  participant:{personId:'p',name:'김',provider:'openai',boundary:'seatbelt'}};
const chain = {kind:'account',origin:'a',resumes:1,waits:2,hops:3,overload:1,visited:['old'],
  accounts:{codex:'old',claude:null},deliverySlot:'codex:old',
  from:{engine:'codex',model:'opus',account:'first'},to:{engine:'codex',model:'opus',account:'old'}};
const delivery = (delegationIds,text,childIds) => ({delegationIds,chars:text?.length??7,text,childIds});
const first = delivery(['한','b'],'앞😀',['가','나']);
const last = delivery(['b','c','b'],'뒤\n끝',['나','다']);
const base = {id:'c',prompt:'요청',status:'failed',reply:'',progress:'',usage:null,createdAt:at};
const turn = {...base,attemptId:'try',engineTurnId:'e',approvals:[],sentFrom:{},appActions:[],
  asyncQuestions:[],browser:{},attachments:[],resultFiles:[],generated:[],execution,restartAsk:{},
  continuation:'a',noParentReport:true,checkpoint:{},answerLanguage:{},plan:{},planOf:'a',reviseOf:'b',
  engineModels:['m'],costUsd:0.1,handoff:{},relocated:{from:'/a',to:'/b'},delivery:last,rules:{},
  context:{tokens:3,max:4096},evidence:{},chatRefs:[],merged:[],steers:[],activity:[],nativeAgents:[],
  activityDropped:1,progressI18n:wire,error:'limit',errorI18n:wire,failure:'usage-limit',failureCause:{},
  recovery:chain,autoContinue:{of:'a',round:1},recoveryEnd:'delivery',budget:{},changes:[],changesDropped:1,
  suggestions:['more'],report:{},dispatch:'sent',dispatchedAt:at,interruption:'app-exit',unknownResolvedAt:at,
  persistenceError:'',completedAt:at,memory:{},memoryCandidates:[],memoryAuto:true,engineEndId:'end',settingsTopic:'s',
  requestSource:{result:[]},autoCompactions:[{preTokens:42}],startChoice:{engine:'codex',reason:'limit'}};
const session = {id:'s',title:'채팅',tagId:'tag',customTitle:true,pinned:true,folderId:'f',projectId:'p',
  rolePolicy:{},rolePolicyState:'retired',rolePolicyRevision:'1',policyProjectId:'p',sourcesOff:true,
  web:{},memoryOff:true,mcpOff:['a'],commandAllows:[],scheduled:{scheduleId:'x',runId:'r',name:'test'},
  noFolder:true,projectPath:'/fixture',engine:'codex',model:'opus',effort:'high',speed:'fast',mode:'plan',
  approval:'ask',approvalOverride:'ask',account:'old',engineThreads:{},externalThread:{},createdAt:at,
  updatedAt:at,seenAt:at,pendingAttachments:[],excludedScenes:[],queue:[],compactions:[],relocations:[],
  restores:[],recovery:{},budget:{},delegations:[],parent:{},childResults:[],settingsAssistant:{fromSessionId:'s0'},
  settingsProposals:[],importedFrom:{source:'lair',id:'s2',updatedAt:at,importedAt:at},terminal:{},worktreeId:'w',
  isolation:{},chatFolder:{},branch:{},sync:{},canceledUsage:[],lastCanceled:{},autoCompactTokens:150000,
  effectiveAutoCompactTokens:150000};
function* variants() {
  yield {};
  yield {temporary:true,runAs:{personId:'p',name:'김'},t:{copiedFrom:{sessionId:'s',turnId:'t'},
    imported:{engine:'claude',tools:3,clipped:true},persistenceError:'disk'}};
  yield {legacy:true,info:undefined,chain:{...chain,deliverySlot:undefined},bodies:[undefined]};
  yield {legacy:true,info:{available:true,state:'ready',minimumVersion:'',detail:''},bodies:[delivery(['d'],'old')]};
  for(const v of [{missing:true},{absent:true},{empty:true},{notLast:true},{temporary:true},
    {runAs:{personId:'p',name:'N'}},{idle:false},{pickable:false},{ready:false},
    {account:null,pickable:false},{account:'',pickable:false},{account:'old'},{account:null,x:{account:undefined}},
    {account:'old',idle:false},{pickable:false,ready:false},{missing:true,idle:false},{account:'계정😀'.repeat(500)}]) yield v;
  for(const t of [{status:'completed'},{status:'running'},{failure:'auth'},{failure:undefined},{persistenceError:'disk'},
    {copiedFrom:{sessionId:'s0',turnId:'a'}},{imported:{engine:'codex',tools:1,clipped:true}}]) yield {t};
  const model=info.models[0], low={...model,efforts:[{value:'low',description:'낮음'}]};
  for(const effort of ['low','high','',null,undefined,'강도😀','{effort} $&','한글'.repeat(3000)])
    for(const models of [undefined,[],[low],[{...low,efforts:[]}],[{...low,efforts:undefined}]])
      yield {x:{effort},info:{...info,models}};
  for(const id of ['resolved','claude-opus-5-5','claude-opus-5-','claude-sonnet-5-5','claude-haiku-4','opus[1m]','missing',''])
    for(const models of [[low,{...low,id:'sonnet'},{...low,id:'haiku'}],[low,{...model,id}],[{...low,resolvedModel:id},model]])
      yield {x:{model:id},info:{...info,models}};
  const win={...info.limits.windows[0],scope:undefined,usedPercent:100};
  for(const engine of engines) for(const state of states) for(const credit of [false,true])
    for(const credits of [undefined,{hasCredits:false,unlimited:false},{hasCredits:true,unlimited:false},{hasCredits:false,unlimited:true}])
      for(const limitResetsAt of [undefined,iso(0),iso(1),'bad']) {
        yield {x:{engine},credit,info:{...info,state,limitResetsAt,limits:{...info.limits,credits}}};
      }
  for(const usedPercent of [99.99,100,101]) for(const checkedAt of [iso(-60001),iso(-60000),iso(-59999),'bad'])
    for(const minutes of [undefined,1]) for(const state of ['ready','usage-limit'])
      for(const limitResetsAt of ['1970-01-01',undefined,iso(-1),iso(1)]) {
        const w={...win,id:'grok-free',usedPercent,minutes,checkedAt};
        yield {info:{...info,state,limitResetsAt,limits:{windows:[win,w]}}};
      }
  for(const scope of [undefined,'','model']) for(const resetsAt of [iso(0),iso(-1),iso(1),iso(80000),'bad',undefined,'2026-12-14T12:34:56+09:00'])
    for(const usedPercent of [99.999,100,112]) yield {info:{...info,limits:{windows:[
      {...win,resetsAt:iso(9)}, {...win,scope,usedPercent,resetsAt}, {...win,resetsAt:iso(3)}]}}};
  for(const limitResetsAt of [undefined,'',iso(0),iso(-1),'invalid',iso(1)]) yield {info:{...info,limitResetsAt,limits:undefined}};
  const missing=delivery(['b'],undefined);
  for(const bodies of [[],[undefined],[delivery([],undefined)],[missing],[delivery(['b'],'')],[missing,last],
    [first,missing,last],[first,delivery(['d','c'],'body'),last],[last,last],[first,undefined,missing],
    [delivery(['x'],' \t\n')],[delivery(['x'],'a\0b\r\n')],[delivery(['x'],'text',[])]])
    for(const origin of ['a','b','c','lost']) for(const end of ['a','b','c','lost'])
      yield {bodies,chain:{...chain,origin},end};
  const ids=n=>Array.from({length:n},(_,i)=>'id'+i);
  for(const n of [48,49,50]) {
    yield {bodies:[delivery(ids(n),'x'),delivery(['z'],'y')]};
    yield {bodies:[delivery(['x'],'x',ids(n)),delivery(['z'],'y',['z'])]};
    yield {bodies:[missing,delivery(ids(n),'x'),delivery(['z'],'y')]};
  }
  for(const n of [89999,90000,90001]) {
    yield {bodies:[delivery(['x'],'😀'.repeat(44998)+'한'.repeat(n-89996))]};
    yield {bodies:[delivery(['x'],'가'.repeat(n-3)),delivery(['y'],'끝')]};
    yield {bodies:[delivery(['x'],'x'.repeat(n-2)),delivery(['y'],'😀')]};
  }
  // Combined overflow must not mask an earlier unreadable, nonduplicate body.
  yield {bodies:[missing,delivery(['x'],'한'.repeat(50000)),delivery(['y'],'한'.repeat(50000))]};
  yield {bodies:[delivery(['x'],'before'),delivery(['x'],undefined)]};
  yield {bodies:[delivery(['x'],undefined),delivery(['x'],'after')]};
  yield {bodies:[delivery(['x','b'],undefined),last]};
  yield {bodies:[delivery(['x'],'a'.repeat(44999)),delivery(['y'],'b'.repeat(44999))]};
  yield {bodies:[delivery(['x'],'a'.repeat(45000)),delivery(['y'],'b'.repeat(44999))]};
  yield {info:{...info,state:'usage-limit',models:[{...model,efforts:[{value:'low'}]}]},bodies:[missing]};
  yield {info:{...info,models:[{...model,efforts:[{value:'low'}]}]},bodies:[missing]};
  yield {x:{model:'',effort:'high'},info:{...info,models:[{...low,resolvedModel:undefined}]}};
  yield {bodies:Array.from({length:200},(_,i)=>delivery(['d'+(i%50)],'본문'+i,['c'+i]))};
}
export function* cases() {
  let index=0;
  for(const v of variants()) for(const lang of ['en','ko']) {
    const x=v.absent?undefined:v.legacy?{engine:'codex',model:'opus',projectPath:'/fixture',approvalPolicy:'on-request',sandbox:'none'}:
      {...execution,...v.x};
    const t={...(v.legacy?base:turn),failure:'usage-limit',...v.t,execution:x};
    const bodies=v.bodies??[first,undefined,last];
    const turns=bodies.map((body,i)=>({...base,id:i===bodies.length-1?'c':i===0?'a':'t'+i,
      delivery:body&&{...body,text:undefined}}));
    if(turns.length===3) turns[1].id='b';
    if(turns.length) Object.assign(turns.at(-1),t,{delivery:turns.at(-1).delivery});
    if(v.empty) turns.length=0;
    if(v.notLast) turns.push({...base,id:'after'});
    const s={...(v.legacy?{id:'s',title:'',projectPath:'',model:'opus',createdAt:at,updatedAt:at}:session),
      turns,temporary:v.temporary,runAs:v.runAs,instructionLanguage:lang};
    const details=new Map(turns.map((item,i)=>[item.id,bodies[i]]));
    yield {info,account:'new',chain,ready:true,idle:true,pickable:true,credit:false,end:'c',...v,
      session:s,turn:v.missing?undefined:(turns.find(item=>item.id==='c')??t),
      details,lang,read:index++%3};
  }
}
