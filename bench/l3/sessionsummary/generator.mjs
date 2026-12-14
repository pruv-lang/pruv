// Deterministic synthetic records. Unread product fields are populated on the
// full records as noise, not used to manufacture any expected summary values.
const at = n => new Date(Date.UTC(2026, 11, 1, 0, 0, n)).toISOString();
const text = {key:'wireRecords.store.sessionFormat', args:{name:'한글 🪐', count:3}};
const question = {id:'q',at:at(1),text:'?',questions:[{title:'선택',options:['예','아니요']}]};
const turn = (status, n=5) => ({id:'t'+n, prompt:'테스트', status, reply:'', progress:'', usage:null, createdAt:at(n)});
const task = (status,n) => ({id:'job'+n,status,engine:'codex',model:'m',createdAt:at(n)});
const queue = (...states) => states.map((state,i)=>({id:'q'+i,text:'작업',state,createdAt:at(i)}));
const attention = (kind,n) => ({key:kind+n,kind,at:at(n),sessionId:'full',sessionTitle:'세션',detail:'알림'});
const old = (id,n=1) => ({
  session:{id,title:'',projectPath:'/demo',model:'m',createdAt:at(0),updatedAt:at(n),turns:[]},
  attention:[], canDelete:false,
  parts:{commentCount:0,approval:'ask',locked:{},ending:false,parentLive:false,running:false,effectiveAutoCompact:null}
});

function filled() {
  const t = {
    ...turn('running'),attemptId:'try',engineTurnId:'remote',approvals:[],sentFrom:{sessionId:'parent'},
    appActions:[],asyncQuestions:[question],browser:{tabs:[]},attachments:[],resultFiles:[],generated:[],
    execution:{engine:'codex'},restartAsk:{text:'restart'},continuation:'continue',noParentReport:true,
    checkpoint:{id:'cp'},answerLanguage:'ko',copiedFrom:{sessionId:'old',turnId:'t1'},imported:{source:'lair'},
    plan:{status:'pending'},planOf:'p',reviseOf:'r',engineModels:['m'],costUsd:0.03,handoff:{text:'next'},
    relocated:{from:'a',to:'b'},delivery:{delegationIds:['job2'],chars:1,text:'a',childIds:['child']},
    rules:{files:[]},context:{tokens:1,max:200000},evidence:{files:[]},chatRefs:[],merged:[],steers:[],
    activity:[],nativeAgents:[],activityDropped:1,reply:'완료',progress:'진행',progressI18n:text,
    error:'err',errorI18n:text,failure:'other',failureCause:'overloaded',recovery:{round:1},
    autoContinue:{of:'t2',round:1},recoveryEnd:{kind:'done'},budget:{id:'budget'},changes:[],changesDropped:1,
    suggestions:['a'],report:{verified:['ok']},dispatch:'sent',dispatchedAt:at(3),interruption:'app-exit',
    unknownResolvedAt:at(6),persistenceError:'write',usage:{input:1,output:2},completedAt:at(7),
    memory:{text:'demo'},memoryCandidates:[],memoryAuto:true,engineEndId:'end',settingsTopic:'ui',
    autoCompactions:[{preTokens:123}],startChoice:{engine:'codex'},requestSource:{result:[]}
  };
  const a = {
    ...attention('result',3),turnId:t.id,queueItemId:'q0',request:'질문',requestI18n:text,detailI18n:text,
    count:3,approval:{id:'a',attemptId:'try',kind:'command',command:'echo demo',cwd:'/demo'},
    approvalId:'a',delegationId:'job2',checks:{number:7,title:'CI',outcome:'pass',folder:'/demo',url:'https://example.invalid'},
    scheduleId:'daily',sync:'conflict'
  };
  const session = {
    ...old('full').session,startChoice:t.startChoice,title:'세션 🪐',tagId:'tag',instructionLanguage:'ko',
    temporary:true,customTitle:true,pinned:true,folderId:'folder',projectId:'project',rolePolicy:{roles:[]},
    rolePolicyState:'retired',rolePolicyRevision:'rev',policyProjectId:'project',sourcesOff:true,
    web:{enabled:true},memoryOff:true,mcpOff:['demo'],commandAllows:[],
    scheduled:{scheduleId:'daily',runId:'run',name:'매일'},noFolder:true,engine:'claude',effort:'high',
    speed:'standard',mode:'execute',approval:'ask',approvalOverride:'full',account:'synthetic',
    runAs:{personId:'person',name:'가'},engineThreads:{codex:{id:'thread'}},externalThread:{id:'remote'},
    seenAt:at(2),turns:[turn('completed',1),t],pendingAttachments:[],excludedScenes:[],
    queue:queue('held','waiting','pending'),compactions:[{...task('running',3),kind:'summary'},task('completed',0)],
    relocations:[],restores:[],recovery:{turnId:t.id},budget:{id:'budget'},
    delegations:[{...task('running',2),mode:'command',directory:'/demo',task:'demo',turnId:t.id}],
    parent:{sessionId:'parent',createdAt:at(0),by:'user'},childResults:[],
    settingsAssistant:{fromSessionId:'parent',doneTopics:[],topics:{turnId:t.id,show:true}},settingsProposals:[],
    importedFrom:{source:'lair',id:'old',updatedAt:at(0),importedAt:at(1)},
    terminal:{cliSession:'cli',started:true,state:'ended',stateAt:at(3),lastPrompt:'?',doneAt:at(6),launchedAt:at(1)},
    worktreeId:'tree',isolation:{kind:'worktree',base:'main',auto:true},chatFolder:{root:'/',path:'/demo',made:true},
    branch:{rootId:'root',fromSessionId:'old',atTurnId:'t1',kind:'edit',startOp:'op',requestId:'req',
      first:{id:'first'},missing:['gone'],compare:{where:'folder',head:'main'},createdAt:at(1)},
    sync:{owner:'o',ownerName:'owner',originProjectPath:'/src',originProjectName:'src',conflictOf:'other',
      conflictFrom:'copy',conflictReason:'diverged',conflictTitleI18n:text},
    autoCompactTokens:0,effectiveAutoCompactTokens:200000,canceledUsage:[],lastCanceled:{turnId:t.id}
  };
  return {session,attention:[a],canDelete:true,parts:{commentCount:3,syncForeign:'외국',approval:'workspace',
    locked:{lockedReason:'locked',lockedReasonI18n:text},ending:true,sourceRoot:'/src',parentLive:true,
    running:false,effectiveAutoCompact:150000}};
}

export function* cases() {
  function* repeat(entries,hide=false) {
    for(const reuse of [false,true,true]) yield {entries,hide,reuse};
  }
  yield* repeat([]);
  const full=filled(), a=old('a'), b=old('b'), c=old('c',3);
  const rows=[a,b,c,full];
  yield* repeat(rows);
  yield* repeat(rows,true);
  full.canDelete=false;
  yield* repeat(rows);
  a.session.pinned=true;
  yield* repeat(rows);
  c.session.updatedAt=at(1);
  yield* repeat(rows);
  b.session.pinned=true;
  c.session.pinned=true;
  yield* repeat(rows);
  rows.reverse();
  yield* repeat(rows);
  rows.splice(2,1);
  yield* repeat(rows);
  rows.push(old('d'));
  yield* repeat(rows);
  yield* repeat(Array.from({length:129},(_,i)=>{
    const e=old('tie'+i,(i*11)%7);
    e.session.pinned=i%4===0;
    if(i%3===0) e.session.temporary=true;
    return e;
  }),true);

  // Mutations on a reusable row, many with no updatedAt change.
  const e=old('full'), s=e.session, p=e.parts;
  s.turns=[{...turn(undefined),asyncQuestions:[]}];
  yield* repeat([e]);
  s.turns=[];
  for(const title of ['', '한글\n𝄞\t🙂', '长🥝'.repeat(4096)]) {
    s.title=title;
    yield* repeat([e]);
  }
  s.title='세션';
  Object.assign(s,{projectId:'',tagId:'',worktreeId:'',approvalOverride:'',sync:{conflictOf:''},
    chatFolder:{made:true,path:''},parent:{sessionId:'parent'},terminal:{started:false}});
  Object.assign(p,{ending:true,sourceRoot:'',syncForeign:'',locked:{lockedReason:''}});
  yield* repeat([e]);
  for(const mutate of [
    ()=>p.commentCount=9, ()=>p.parentLive=true, ()=>p.locked.lockedReason='잠김',
    ()=>s.terminal.state='asking', ()=>s.terminal.started=true, ()=>s.terminal.doneAt=at(9),
    ()=>s.runAs={personId:'p',name:'first'}, ()=>s.runAs.name='second', ()=>s.worktreeId='tree',
    ()=>s.chatFolder.path='/other', ()=>s.chatFolder.path=s.projectPath, ()=>s.chatFolder.made=false,
    ()=>s.autoCompactTokens=250000, ()=>p.effectiveAutoCompact=200000, ()=>s.sync.conflictOf='id',
    ()=>s.queue=queue('pending','waiting'), ()=>s.queue=queue('held','held')
  ]) { mutate(); yield* repeat([e]); }
  const kinds='approval question failed unknown held result delegation plan checks schedule sync budget browser-wait'.split(' ');
  for(const kind of kinds) {
    e.attention=[{...attention(kind,1),sync:'conflict'}];
    yield* repeat([e]);
  }
  e.attention=[{...attention('sync',1),sync:'failing'}];
  yield* repeat([e]);
  for(const times of [[at(1),at(5),at(2),at(3)],['bad',at(2),at(4)],[at(1),'bad',at(3)],[at(2),at(1)],[at(1),at(2)],[at(1),at(1)],[at(1),'2026-12-01T09:00:01+09:00'],['bad',at(2)],[at(2),'bad'],
    ['2026-12-01T08:00:00+09:00',at(1)],[at(1),'2026-11-30T23:00:00-04:00']]) {
    e.attention=times.map((at,i)=>({...attention(i?'failed':'result',i),at}));
    yield* repeat([e]);
  }
  e.attention=[{...attention('sync',1),sync:'failing'},attention('question',2),attention('unknown',3)];
  for(const status of ['running','stopping','waiting-approval','completed','failed','interrupted','unknown']) {
    s.turns=[{...turn('running',0),asyncQuestions:[question]},turn(status)];
    yield* repeat([e]);
    s.turns[1].asyncQuestions=[question];
    p.running=false;
    yield* repeat([e]);
    p.running=true;
    yield* repeat([e]);
  }
  s.turns=[];
  s.compactions=[task('running',3)];
  yield* repeat([e]);
  s.compactions=[];
  s.delegations=[{...task('running',4),mode:'command'}];
  yield* repeat([e]);
  s.delegations=[];
  for(const n of [1,4,7]) for(const mode of ['command','research']) for(const status of ['running','completed']) {
    s.turns=[turn('stopping')];
    s.compactions=[task('running',4),{...task(status,2),kind:'summary'}];
    s.delegations=[{...task(status,n),mode},{...task('running',6),mode:'research'},{...task('failed',0),mode:'command'}];
    yield* repeat([e]);
  }
}
