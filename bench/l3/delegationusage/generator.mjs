// Reuse the populated Session and Turn used by the neighboring shadow.
import {cases as summaries} from '../sessionsummary/generator.mjs';

const at = '2026-12-14T00:00:00.000Z';
const text = {key:'synthetic',args:{title:'기록'}};
const engine = 'codex', model = 'demo';
const account = {id:'계정🪐',name:'이름'};
const long = {id:'가🚀\n'.repeat(2048),name:'長'.repeat(4096)};
const usage = {inputTokens:17,cachedInputTokens:3,cacheWriteTokens:7,outputTokens:5};
const current = {engine,account,usage,costUsd:0.0000005};
const prior = {...current,engine:'claude',costUsd:0.0123456};
const attempt = {
  ...current,id:'a',workerStarted:true,index:1,model,effort:'high',speed:'standard',
  priorUsage:[prior],status:'completed',place:{kind:'copy',dir:'/demo'},
  placeRemoved:{at,reason:'done'},ignoredNew:['demo'],startCheckpoint:'start',afterCheckpoint:'end',
  files:[{path:'demo',kind:'added',added:1,removed:0,binary:false,reason:'demo',reasonI18n:text}],
  filesError:'demo',filesErrorI18n:text,blocked:'demo',blockedI18n:text,resultUnknown:true,
  reapFailed:true,defaultAccount:true,reply:'완료',partialReply:'부분',toolFailures:[],
  engineModels:[model],error:'demo',errorI18n:text,pid:1,pidStartedAt:1,startedAt:at,completedAt:at
};
const supervisor = {pid:1,startedAt:at,supervisorPid:2};
const job = {
  ...current,id:'d',turnId:'t',budgetId:'b',model,mode:'write',directory:'/demo',task:'작업',
  command:'demo',description:'demo',timeoutMinutes:1,exitCode:0,outputFile:'demo',
  outputTruncated:true,outputFileError:'demo',outputFileErrorI18n:text,supervisor,
  resultFileError:'demo',unknownReason:'demo',unknownReasonI18n:text,unknownProcess:'gone',
  worker:supervisor,unknownReleasedAt:at,attempt:1,retryOf:'p',followupOf:'p',followupCount:1,
  deliveryWait:true,delivery:{attempts:[]},stopReason:'user',status:'completed',createdAt:at,
  completedAt:at,result:'done',resultTruncated:true,hasResult:true,
  archived:{at,result:true,partialResult:true,activity:true,task:true},partialResult:'demo',
  toolFailures:[],error:'demo',errorI18n:text,engineModels:[model],deliveredTurnId:'t',
  correctedAt:at,correctionDeliveredTurnId:'t',write:{root:'/demo',git:true,scopeRel:'.',
    startRel:'.',attemptsRequested:1,baseCheckpoint:'cp',undoExpiredAt:at,attempts:[attempt],
    ops:[],outcome:{kind:'discarded',at}},role:'implement',policySource:'project',effort:'high',
  speed:'standard',fallback:'demo',fallbackI18n:text,startChoice:{engine},handoffs:[],
  requested:{role:'implement'},mainApply:{attempt:1,at,state:'done'},restartNotice:true,
  deliveryCanceled:true,interruption:'app-exit',restartQueued:true,
  pendingApproval:{id:'p',command:'demo',cwd:'/demo',reason:'demo',at},applyWaiting:true,
  origin:'direct',direct:{requestId:'r',clientRequestId:'c',task:'demo',at,approval:'ask'},
  deadlineAt:at,resolved:{by:'role'},priorUsage:[prior],leftover:'/demo',progress:{tools:1,at},
  activitySummary:{tools:1},activity:[],runs:[],outcome:{kind:'done'},
  usageTotal:{runs:1,known:1,...usage,costUsd:1,costKnown:1},followupAllowed:true,
  followupTarget:{engine,model}
};
const summary = {
  id:'s',engine,account:account.id,threadId:'th',model,afterTurnId:'t',kind:'summary',source:'thread',
  coversTurnId:'t',inputTurns:1,skippedTurns:0,fellBack:true,usage,costUsd:0.0000015,
  restart:{documents:[],reusedId:'r',askId:'a',auto:true,reason:'demo',next:'next',newWork:true},
  status:'completed',trigger:'auto',threshold:{tokens:1,max:2,percent:50,limit:1},createdAt:at,
  completedAt:at,preTokens:1,postTokens:0,durationMs:1,summary:'요약',summaryTail:{chars:1,i18n:text},
  hasSummary:true,summaryChars:2,error:'demo',errorI18n:text,importedSummary:{confirmed:[],discardedAt:at}
};
const saved = {engine,requests:3,known:2,inputTokens:18,cachedInputTokens:1,outputTokens:4,costUsd:0.25,costKnown:1};
const turn = {id:'t',prompt:'',reply:'',progress:'',createdAt:at,status:'completed',
  execution:{engine},dispatch:'sent',usage,costUsd:0.0000005};
const old = {id:'old',projectPath:'/demo',title:'',createdAt:at,updatedAt:at,model,turns:[]};
const done = {mode:'research',status:'completed',...current};
const write = attempts => ({mode:'write',status:'completed',account,write:{attempts}});
const amounts = [undefined,0,0.0000005,0.0000015,0.0000004999999999,0.33333333,1.2345678,999999.9999995];
const readings = [undefined,null,usage,{inputTokens:0,cachedInputTokens:0,outputTokens:0,cacheWriteTokens:0},
  {inputTokens:1,outputTokens:2},{inputTokens:4,cachedInputTokens:null,outputTokens:7,cacheWriteTokens:2},
  {...usage,inputTokens:Number.MAX_SAFE_INTEGER,outputTokens:2**52,cachedInputTokens:2**49,cacheWriteTokens:2**47}];

export function* cases() {
  const base = [];
  for (const batch of summaries()) {
    base.push(...batch.entries);
    if (base.some(e=>e.session.id==='full')) break;
  }
  const full = base.find(e=>e.session.id==='full').session;
  yield {...full,turns:[{...full.turns.at(-1),usage},turn],canceledUsage:[saved],
    delegations:[job,{...job,mode:'check'}],compactions:[summary,{...summary,restart:undefined}]};
  yield old;
  yield {...old,turns:[{status:'completed'},{status:'failed',execution:{engine},usage:null}],
    delegations:[{mode:'command',status:'completed'},{mode:'write',status:'completed'},{mode:'generate',status:'completed'},write([])]};
  for (const status of ['completed','failed','interrupted','running','waiting-approval','stopping','unknown','canceled'])
    for (const extra of [{},{copiedFrom:{sessionId:'p',turnId:'t'}},{imported:{source:'lair'}},
      {dispatch:'pending'},{interruption:'app-exit'},{execution:undefined},{execution:{engine:''}},{dispatch:undefined}])
      yield {...old,turns:[{...turn,status,...extra}]};
  for (const u of readings) for (const costUsd of amounts) {
    const e = {usage:u,costUsd};
    yield {...old,turns:[{...turn,...e},{...turn,execution:{engine:'claude'}},turn,{...turn,...e}],
      canceledUsage:[saved,{...saved,engine:'agy',costUsd:undefined,costKnown:undefined},
        {...saved,requests:7,costUsd,costKnown:undefined},{...saved,costUsd:undefined,costKnown:2}],
      delegations:[{...done,...e},{...done,priorUsage:[{...prior,...e},current],...e}],
      compactions:[{...summary,...e,restart:undefined},{...summary,restart:{reusedId:''}}]};
  }
  for (const mode of ['research','generate','check','command','write'])
    for (const status of ['running','failed','completed','interrupted','unknown'])
      for (const priorUsage of [undefined,[],[prior],[current,prior,{usage}]])
        yield {...old,delegations:[{...done,mode,status,priorUsage,write:{attempts:[attempt]}}]};
  for (const status of ['preparing','running','failed','completed','interrupted','unknown'])
    for (const workerStarted of [undefined,true])
      for (const extra of [{},{usage:null},{costUsd:0},{usage},{engineModels:[]},{engineModels:['m']}])
        for (const priorUsage of [undefined,[],[prior]]) {
          const a = {engine,status,workerStarted,priorUsage,...extra};
          yield {...old,delegations:[write([a,{...a,defaultAccount:true},{...a,account:{id:'b',name:'B'}},
            {engine:'grok',usage,status:'completed'}])]};
        }
  for (const status of ['completed','failed','running','interrupted','unknown'])
    for (const kind of [undefined,'summary'])
      for (const restart of [undefined,{}, {newWork:true},{reusedId:''},{reusedId:'r'}])
        yield {...old,compactions:[{...summary,kind,status,restart}]};
  const engines = ['agy','claude','codex','grok','opencode','kiro','qwen','gemini','copilot','cursor','',undefined];
  for (const accounts of [[undefined,{id:'',name:'empty'},account,long],[long,account,{...account,name:'new'},undefined],
    [{id:'',name:''},undefined,{id:'가\n나',name:'🚀'},account]]) {
    yield {...old,delegations:accounts.flatMap(a=>engines.map((engine,i)=>({...done,engine,account:a,
      role:[undefined,'review','design','implement'][i%4]}))),turns:[{...turn,execution:{engine:long.id}}]};
  }
  for (let i=0;i<128;i++) {
    const delegations = Array.from({length:24},(_,j)=>{
      const k=i*17+j*7;
      const e={engine:engines[k%engines.length],usage:readings[(i+j)%readings.length],
        costUsd:amounts[k%amounts.length],account:k%3?{id:'id'+k%5,name:'계정'+j}:undefined};
      return {...e,role:[undefined,'verify','review','design','research'][k%5],
        mode:['research','write','generate','check','command'][j%5],status:k%4?'completed':'running',
        priorUsage:[e,prior],write:{attempts:[{...e,status:'failed',workerStarted:true,priorUsage:[e]},attempt]}};
    });
    yield {...old,delegations,turns:delegations.map(e=>({...turn,execution:{engine:e.engine},usage:e.usage,costUsd:e.costUsd}))};
  }
}
