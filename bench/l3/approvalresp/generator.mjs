import {cases as restarts} from '../restartblockers/generator.mjs';
const deviceId='a1234567-89AB-cdef-0123-456789abcdef';
const at='2025-02-03T00:00:00.000Z';
const local={via:'local'}, scheduled={via:'local',scheduled:true};
const remote={via:'remote',deviceId,deviceName:'태블릿'};
const ai={via:'ai',sessionId:'helper',turnId:'turn-ai',chainId:'chain',chainCount:1,root:local};
const origins=[undefined,local,scheduled,remote,{...remote,ai:{}},{...remote,ai:{sessionTitle:'AI'}},ai];
const kinds=['command','file-change','question','elicitation','browser-origin','browser-handoff','browser-action','mcp-tool','app-action'];
const questions=['고를래?','why?'].map(question=>({question,header:'🧑‍💻',multiSelect:false,
  options:['a','b'].map(label=>({label,description:'옵션'}))}));
const answers={'고를래?':'가\n나 🐈','why?':' b '};
const plan={id:'plan',state:'running',title:'일',steps:[],summary:'진행',stopRequested:false};
const allow={id:'old',engine:'codex',command:'echo 안녕\n🙂',tool:'shell',cwd:'/작업',at,from:'device'};
const wire={key:'wireWork.progress.allowed'};

function make(kind='command',{decision='accept',status='pending',a={},t={},s={},r={},from,d={},multiple=false}={}){
  const approval={id:'A',attemptId:'attempt',kind,status,cwd:allow.cwd,createdAt:at,
    ...({
      command:{command:allow.command,repeat:{tool:allow.tool}},
      question:{questions,...(status==='accepted'?{answers}:{})},
      elicitation:{elicitation:{serverName:'synthetic',mode:'form',message:'이름',fields:[]}},
      'app-action':{appAction:{action:'edit',title:'test',plan}},
      'mcp-tool':{mcp:{serverId:'i',label:'tool',slug:'read',tool:'read',title:'조회',readOnly:true,
        fingerprint:'fp',revision:1,input:'{}',changed:true,destructive:true,writeConfirm:true,authGen:1}},
      'browser-action':{browserAction:{risks:[],op:'click',origin:'https://example.org',url:'https://example.org/'}},
      'browser-origin':{origin:'https://example.org',url:'https://example.org/'},
      'browser-handoff':{tabId:'tab',reason:'확인',reasonI18n:wire}
    })[kind],...a};
  const turn={id:'T',attemptId:'attempt',status:'waiting-approval',prompt:'시작\n',reply:'',progress:'대기',
    progressI18n:wire,usage:null,createdAt:at,execution:{engine:'codex',approval:'workspace'},
    approvals:multiple?[{...approval,id:'B',status:'accepted'},approval,{...approval,id:'C',status:'pending'}]:[approval],...t};
  const session={id:'S',title:'합성',projectPath:'/project',model:'model',createdAt:at,updatedAt:at,
    turns:multiple?[{...turn,id:'prev',approvals:[]},turn,{...turn,id:'next',approvals:[]}]:[turn],...s};
  const request={kind:'respond-approval',sessionId:'S',turnId:'T',approvalId:'A',attemptId:'attempt',decision,
    ...(kind==='question'&&decision==='accept'?{answers}:{}),...r};
  return structuredClone({session,request,from,d});
}

export function* cases(){
  for(const kind of kinds){
    for(const status of ['pending','accepted','declined','expired']){
      for(const decision of ['accept','decline','cancel']){
        yield make(kind,{status,decision});
        yield make(kind,{status,decision,multiple:true,from:ai,r:{by:'  이름 🧩  ',byDevice:deviceId,byFrom:'device',remember:true}});
      }
    }
    for(const d of [{missing:true},{current:false},{aborted:true},{waiting:false},{failCheck:1},{failCheck:2},{failSave:true}])
      yield make(kind,{d,from:remote});
    for(const r of [{allowFor:'session'},{handoff:'agent'},{raiseToFull:true},{content:{}},{scope:'project-all'},{answers:{}},
      {by:'',byDevice:'',byFrom:'invalid',remember:true},{byFrom:'local',remember:true},{attemptId:'no'},{turnId:'absent'},{approvalId:'absent'}])
      yield make(kind,{r});
    yield make(kind,{a:{attemptId:'wrong'}});
    yield make(kind,{t:{attemptId:'wrong'}});
    yield make(kind,{t:{execution:undefined,progressI18n:undefined},r:{allowFor:undefined,handoff:undefined,content:undefined}});
  }
  for(const from of origins){
    for(const claim of [...origins,{...remote,deviceId:'other'}]){
      yield make('question',{from,d:{claim:claim&&{from:claim}},multiple:true});
    }
    yield make('question',{from,t:{sentFrom:remote}});
    yield make('elicitation',{from,r:{content:{ok:true},noElicitation:true,byAi:{sessionId:'orig',turnId:'orig'}}});
  }
  for(const value of [undefined,null,[],true,42,{},answers,{'why?':'b'}, {...answers,extra:'x'},
    ...['',' ',false,12,null,{},['a'],'\u0085','\ufeff\u3000','a'.repeat(4000),'a'.repeat(4001),'😀'.repeat(2000),'😀'.repeat(2001)]
      .map(v=>({...answers,'why?':v}))])yield make('question',{r:{answers:value}});
  for(const value of [undefined,{},answers,Object.fromEntries(Object.entries(answers).reverse()),{...answers,'why?':'changed'}])
    yield make('question',{status:'accepted',r:{answers:value}});
  yield make('question',{a:{questions:undefined},r:{answers:{}}});
  yield make('question',{a:{answers:undefined},status:'accepted',r:{answers:{}}});
  for(const by of [undefined,'',' \n ','\u0085','\ufeff  이름\n두 줄\t','가'.repeat(79)+'🙂','a'.repeat(78)+'🙂end','한'.repeat(10000)]){
    for(const byDevice of [undefined,'',deviceId,deviceId.replace('a','g'),deviceId.replace('-','0')])
      yield make('command',{r:{by,byDevice,byFrom:'bad'},a:{answeredBy:'stored',answeredFrom:'device',answeredDevice:'old'}});
  }
  for(const commandAllows of [undefined,[],[allow],[{...allow,cwd:'/other'}],Array.from({length:50},(_,i)=>({...allow,id:''+i,command:''+i}))]){
    for(const byFrom of [undefined,'local','device']){
      for(const failSave of [false,true])yield make('command',{s:{commandAllows},d:{failSave},r:{byFrom,allowFor:'session'},multiple:true});
    }
  }
  for(const a of [{repeat:undefined},{command:''},{command:undefined}])yield make('command',{a,r:{allowFor:'session'}});
  for(const execution of [undefined,{}, {engine:'codex'},...['ask','workspace','full'].map(approval=>({engine:'codex',approval}))]){
    for(const kind of ['command','file-change']){
      for(const status of ['pending','accepted'])for(const approvalOverride of ['ask','full'])
        yield make(kind,{status,t:{execution},s:{approvalOverride},r:{raiseToFull:true}});
    }
    yield make('command',{t:{execution},r:{allowFor:'session',raiseToFull:true}});
  }
  yield make('command',{r:{raiseToFull:true},d:{consent:false}});
  yield make('command',{r:{raiseToFull:true},s:{settingsAssistant:{}}});
  yield make('command',{r:{raiseToFull:true},status:'accepted',a:{raisedToFull:{from:'ask'}}});
  yield make('command',{r:{allowFor:'invalid'}});
  yield make('command',{status:'accepted',a:{allowedFor:'session'}});
  yield make('command',{status:'accepted',a:{allowedFor:'session'},r:{allowFor:'session'}});
  for(const scope of ['once','project','project-all',undefined])for(const kind of ['browser-origin','browser-action'])
    yield make(kind,{r:{scope},d:{actionScope:'project'}});
  for(const handoff of ['agent','bad',undefined])for(const handoffNext of ['agent',undefined])
    yield make('browser-handoff',{r:{handoff},a:{handoffNext},status:'accepted'});
  yield make('app-action',{decision:'cancel',d:{planStop:false}});
  yield make('app-action',{decision:'cancel',a:{appAction:{plan:{...plan,state:'finished'}}}});
  yield make('mcp-tool',{r:{remember:true},a:{mcp:undefined}});
  for(const answers of [{q:null},{q:123},['text'],'not a map',null,[]])
    yield make('question',{a:{answers:undefined},status:'accepted',r:{answers}});
  yield make('question',{d:{hydrate:true},from:local});
  yield make('command',{d:{hydrate:true,failSave:true},multiple:true});
  yield make('elicitation',{from:ai,r:{scope:'once',allowFor:'session',handoff:'agent',raiseToFull:true,
    answers,content:{text:'demo'},by:'이름',byDevice:deviceId,byFrom:'device',remember:true,noElicitation:true}});
  for(const approvals of [undefined,[]])yield make('command',{t:{approvals}});
  yield make('command',{s:{turns:[]}});
  // Full stored approval, including fields a newer reader only forwards.
  const all=make('command',{multiple:true,from:ai,a:{
    itemId:'item',commandI18n:wire,allowedFor:'session',allowedBy:'session',raisedToFull:{from:'ask'},
    appAction:{action:'change',title:'편집',targets:['x'],change:{from:'x',to:'y',fromI18n:['x'],toI18n:['y']},
      undo:'undo',irreversible:true,external:true,details:'text',undoI18n:wire,detailsI18n:[wire],plan,
      chain:{count:1,limit:2,extend:1,path:['a'],next:'b'}},
    mcp:{...make('mcp-tool').session.turns[0].approvals[0].mcp,remember:true},origin:'https://example.org',url:'https://example.org/',
    scope:'project',browserAction:{risks:[],op:'click',origin:'origin',url:'url',target:{role:'link',name:'link'},
      destination:'url',text:'x',dialog:'ok',image:{id:'i',width:2,height:2},rect:{x:0,y:0,width:1,height:1},
      fill:{},insecure:true,remember:true,files:[{name:'file',size:3}]},
    tabId:'t',reason:'why',reasonI18n:wire,handoffNext:'agent',details:'설명',detailsI18n:[wire,'tail'],questions,answers,
    elicitation:{serverName:'synthetic',mode:'form',message:'form',fields:[]},action:'accept',content:{ok:true},answeredBy:'old',answeredDevice:'old',
    answeredFrom:'device',answeredAi:{sessionId:'old',turnId:'old'},auto:true,resolvedAt:at},
    r:{by:'새 이름',byDevice:deviceId,byFrom:'local',allowFor:'session',raiseToFull:true,byAi:{sessionId:'old',turnId:'old'}}});

  const full=restarts().next().value.s;
  const turn=all.session.turns[1];
  all.session={...full,...all.session};
  all.session.turns[1]={...full.turns[0],...turn,sentFrom:local,execution:{...full.turns[0].execution,...turn.execution}};
  all.session.turns[1].approvals[1]={...full.turns[0].approvals?.[0],...turn.approvals[1]};
  yield structuredClone(all);
  delete all.session.settingsAssistant;
  yield all;
}
