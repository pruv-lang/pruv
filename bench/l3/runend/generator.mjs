import {cases as restarts} from '../restartblockers/generator.mjs';

const at='2026-12-14T00:00:00Z', after='2026-12-14T00:00:01Z';
const target={engine:'codex',model:'demo',account:'synthetic'};
const next={kind:'resume',origin:'t',resumes:1,waits:1,hops:1,overload:1,visited:['demo'],
  accounts:{codex:null},deliverySlot:'demo',from:target,to:target};
const recovery={id:'r',turnId:'t',kind:'resume',dueAt:after,at,next,target};
const old={id:'s',projectPath:'/demo',title:'',createdAt:at,updatedAt:at,model:'demo'};
const t={id:'t',status:'completed',createdAt:at,prompt:'',reply:'',progress:''};
const local={via:'local'}, remote={via:'remote',deviceId:'d',deviceName:'기기'};
const ai={via:'ai',sessionId:'from',turnId:'turn',chainId:'chain',chainCount:2,root:local,sessionTitle:'요청',senderApproval:'ask'};
const budget={sessionId:'s',budgetId:'b'};
const failure='앞 요청이 실패해 멈춰 뒀어.', wait='자동으로 이어 가기를 기다리고 있어.';
const failed={key:'wireWork.held.previousFailed'}, waiting={key:'wireWork.held.recoveryWaiting'};
const keyed={key:'wireWork.progress.failed',args:{detail:'데모KEYFORM',count:2}};
const refs=[{hostId:'h',requestId:'r'},{hostId:'h',requestId:'r2'}];
const files=n=>Array.from({length:n},(_,i)=>({id:'f'+i,name:'파일'+i,path:'/demo/f'+i}));
const note=(title,detail)=>({id:'note',kind:'note',at,title,detail});
const report='내용\n<<<LAIR_REPORT>>>\nVerified: KEYFORM 완료';
const suggest='제목\n<<<LAIR_NEXT>>>\n한 번 더\nAgain';
const memory='본문\n<<<LAIR_MEMORY>>>\nproject: remember this';
const q=(id,extra={})=>({id,state:'pending',text:id,createdAt:after,...extra});
function row(turn={},queue,extra={}){
  const {others=[],recovery,...rest}=extra;
  return {s:{...old,turns:[{...t,...turn},...others],queue,recovery},userFirst:false,waitingBatchId:'',
    waiting:false,origin:'t',refs:[],running:[],error:{kind:'other',message:'error'},local:false,
    keys:['KEYFORM','FORMEND','demo"quoted'],escaped:['demo\\"quoted'],progress:'',...rest};
}
export function* cases(){
  const full=restarts().next().value.s;
  const turn={...full.turns[0],id:'t',status:'interrupted',completedAt:at,recovery:next,recoveryEnd:'delivery',
    sentFrom:ai,activity:[note('보류',suggest)],steers:[{...full.turns[0].steers[0],sentFrom:remote}]};
  const all={...full.queue[0],budget,sentFrom:ai};
  yield row(turn,[all],{s:{...full,turns:[turn],queue:[all,q('a'),q('b')],recovery},
    waitingBatchId:'b',waiting:true,refs,running:['t'],progress:'진행',progressWire:keyed,
    error:{kind:'engine',message:'한글 KEYFORMEND',failure:'context-window',cause:'overloaded',i18n:keyed}});
  yield row();
  yield row({status:'interrupted'},[]);
  yield row({},[all],{waitingBatchId:'b',refs});
  const senders=[undefined,local,{...local,scheduled:true},remote,{...remote,deviceId:'other'},
    {...remote,ai:{}},{...remote,ai:{sessionTitle:'다른 대화'}},{...remote,ai:{sessionTitle:'대화'}},
    ai,{...ai,turnId:'2'},{...ai,sessionId:'2'},{...ai,chainId:'2'},{...ai,chainCount:3}];
  for(const sentFrom of senders) for(const second of senders) for(const userFirst of [false,true]){
    yield row({status:'interrupted',completedAt:at},[q('d',{delivery:[],text:''}),
      q('a',{sentFrom,originApproval:'ask',requestSource:all.requestSource,aiWritten:true}),
      q('b',{sentFrom:second,aiWritten:true,startChoice:{engine:'codex'}})],{userFirst,refs});
  }
  for(const opt of [{continuation:'r'},{execution:all.execution},{settingsTopic:'demo'},
    {folderWait:true,mode:'execute',planOf:'p',reviseOf:'r',omitMissingFolders:true,autoContinue:all.autoContinue},
    {budget},{aiWritten:true},{delivery:[]},{state:'held'},{text:''},{createdAt:at},{createdAt:'2000'}]){
    for(const first of [false,true]){
      const a=q('a',opt),b=q('b');
      yield row({status:'interrupted',completedAt:at},first?[a,b]:[b,a]);
    }
  }
  for(const other of [undefined,budget,{...budget,sessionId:'other'},{...budget,budgetId:'other'}]){
    yield row({},[q('d',{delivery:['d'],budget}),q('a',{budget:other})]);
  }
  for(let bits=0;bits<32;bits++){
    const waitingFor={sessionId:'s',title:'제목',batchId:'b',memory:!!(bits&1),prep:!!(bits&2),
      engineUpdate:!!(bits&4),admin:bits&8?'검사 📁':'',children:!!(bits&16)};
    const item={state:'waiting',waitingFor,folderWait:true,mode:'plan',planOf:'t',reviseOf:'a'};
    yield row({},[q('other',{...item,waitingFor:{...waitingFor,batchId:'c'}}),q('1',item),q('p'),q('2',item)],
      {waitingBatchId:'b',userFirst:!!(bits&1)});
  }
  for(const size of [0,1,49996,49997,49998,50000,50001]){
    const text='🚀'.repeat(Math.floor(size/2))+'한'.repeat(size%2);
    yield row({},[q('a',{text}),q('b'),q('c',{text:''})]);
    yield row({},[q('d',{delivery:['d'],text:''}),q('b',{text})]);
  }
  for(const n of [0,1,14,15,16,17]){
    yield row({},[q('a',{attachments:files(n)}),q('b',{attachments:[{...files(1)[0],name:'replacement'}]}),q('c')]);
  }
  for(const heldReason of [undefined,failure,wait,'']) for(const heldReasonI18n of [undefined,failed,waiting,keyed])
    for(const heldFor of [undefined,'','t','other']) for(const delivery of [undefined,[],['d']]){
      yield row({status:'failed',plan:{status:'pending'}},[q('h',{state:'held',heldReason,heldReasonI18n,heldFor,delivery})],
        {recovery,others:[{...t,id:'old',plan:{status:'pending'}},{...t,id:'new',plan:{status:'approved'}}]});
    }
  yield row({},[q('h',{state:'held',heldReason:wait,heldFor:'t'})],{recovery:{...recovery,turnId:'missing'}});
  yield row({},[],{recovery,end:'order-end'});
  for(const head of [{sentFrom:ai},{delivery:[],prompt:'\ufeff　'},{delivery:['d'],attachments:files(1)},
    {delivery:['d'],prompt:'사람'}, {},{autoContinue:{of:'t'}},{recovery:{origin:'missing'}}]){
    for(const steer of [undefined,{status:'accepted'},{status:'sending'},{status:'accepted',delivery:['d']},
      {status:'accepted',delivery:[],sentFrom:ai}]) for(const here of [false,true]){
      const steers=steer?[steer]:[];
      yield row({recovery:{...next,origin:'mid'},autoContinue:{of:'unused'},steers:here?steers:[]},undefined,
        {others:[{...t,id:'head',...head,steers:here?[]:steers},{...t,id:'mid',autoContinue:{of:'head'}}],running:['head','missing']});
    }
  }
  yield row({autoContinue:{of:'absent'}},undefined,{running:['absent']});
  yield row({autoContinue:{of:'head'}},undefined,{others:[{...t,id:'head'},{...t,id:'head',sentFrom:ai}]});
  for(const status of ['completed','unknown','interrupted','failed','running']) for(const waiting of [false,true])
    for(const reply of ['','\n\u3000','\n\ufeff###### **새 글**\nbody','12. 한글','> KEYFORMEND','* demo\\"quoted',
      'a'.repeat(79)+'🚀','🚀'.repeat(40),'글'.repeat(81),'긴 문장'.repeat(2048)])
      yield row({status,reply,error:reply,sentFrom:ai,plan:waiting?{status:'pending'}:undefined,
        errorI18n:waiting?keyed:undefined},undefined,{waiting});
  for(const reply of ['',report,suggest,memory,'› 진행만']) for(const detail of [undefined,'',report,suggest,memory,'LAIR_']){
    yield row({reply,rules:{app:{narration:true}},activity:[note(report),note(suggest,detail),{...note(memory),kind:'tool'}]});
  }
  for(const message of ['','Prompt is too LONG','prompt is too long OUTPUT','TOO MANY TOKENS','exceeds the context',
    'exceeds the available context','context length exceeded','context window exceeded','autocompact is thrashing Tool Output',
    '데모 KEYFORMEND','demo\\"quoted','other']) for(const local of [false,true])
    for(const error of [{kind:'engine',failure:'context-window'},{kind:'engine',failure:'context-window',cause:'overloaded'},
      {kind:'engine',failure:'other',i18n:keyed},{kind:'unknown'},{kind:'wire',i18n:keyed},{kind:'abort'},{kind:'other'}]){
      yield row({reply:local?report:suggest,report:{verified:['old']},failure:'other',failureCause:'overloaded',
        progressI18n:keyed,errorI18n:keyed},undefined,{error:{...error,message},local,progress:'한글',progressWire:local?keyed:undefined});
    }
  // Mixed legacy queues, repeated attachments and links at the end of a chain.
  yield row({},[q('a',{attachments:files(3)}),q('b',{attachments:[{...files(2)[1],name:'new'},...files(1)]})]);
  yield row({},[q('a',{state:'waiting',waitingFor:{sessionId:'s',title:''}})],{waitingBatchId:'b'});
  yield row({},[q('a',{state:'held',heldReason:failure,delivery:['x']})],{recovery:{...recovery,turnId:'gone'}});
  yield row({},[q('a',{state:'held',heldReason:wait,heldFor:'t'})],{recovery:{...recovery,next:{...next,origin:'other'}}});
  yield row({status:'interrupted',completedAt:at},[q('h',{state:'held'}),q('a'),q('w',{state:'waiting'})]);
  yield row({status:'interrupted',completedAt:at},[q('a',{delivery:[],createdAt:after})]);
  yield row({status:'interrupted',completedAt:at},[q('a',{state:'held'})]);
  yield row({status:'interrupted'},[q('a')]);
  yield row({status:'failed',error:'fallback KEYFORM',errorI18n:{key:'old.unknown'}});
  yield row({status:'failed',error:'raw',errorI18n:{key:'wireWork.progress.unknown'}});
  yield row({reply:'끝',activity:[note(report),note(suggest,'')]});
  yield row({reply:'끝',activity:[note(suggest),note(memory)]});
  yield row({reply:'끝',activity:[note(memory),note(report)]});
  yield row({sentFrom:ai,autoContinue:{of:'t'}});
  yield row({recovery:{origin:''},autoContinue:{of:'missing'}},undefined,{running:['missing']});
  yield row({autoContinue:{of:'a0'}},undefined,{others:Array.from({length:64},(_,i)=>({...t,id:'a'+i,
    autoContinue:{of:'a'+(i+1)}})),running:['a64']});
}
