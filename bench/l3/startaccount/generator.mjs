// Synthetic snapshots only. The legacy rows omit optional fields before projection.
export const engines = ['codex','claude','grok','agy','opencode','kiro','qwen','gemini','copilot','cursor'];
export const states = ['ready','checking','usage-limit','unknown','missing','login-required','unsupported-version'];
export const now = Date.UTC(2026,11,14,1,2,3,456);
const iso = delta => new Date(now+delta).toISOString();
const at = iso(0);
const wire = {key:'wireEngine.model.defaultNamed',args:{name:'Opus 긴 이름'}};
const login = {state:'failed',input:'code',url:'https://example.invalid',code:'fixture',expiresAt:at,error:'실패',errorI18n:wire,failure:'expired'};
const capabilities = {images:true,approvals:true,steer:true,steerAttachments:true,stop:true,resume:true,sandbox:'read-only',
  compaction:true,summary:true,questions:true,worker:true,workerModes:['research'],workerNote:'note',accounts:true,
  modes:{plan:{supported:true,reason:'ok'},research:{supported:true,reason:'ok'}},web:{off:true,sites:'none'},rewind:'turn'};
const model = {id:'opus',label:'Opus 5',note:'설명',resolvedModel:'resolved',labelI18n:wire,noteI18n:wire,
  efforts:[{value:'high',description:'높음'}],defaultEffort:'high',
  speeds:[{id:'fast',label:'빠르게',description:'fast',descriptionI18n:wire}],
  local:{providerId:'fixture',kind:'ollama',context:8192,warn:'context-tight'}};
const window = {id:'primary',scope:'Opus',minutes:300,label:'5시간',labelI18n:wire,usedPercent:42.125,
  resetsAt:iso(1800000),resetsText:'later',checkedAt:at};
const limits = {windows:[window],credits:{hasCredits:true,unlimited:false,balance:'10.5'},
  resetCredits:{available:2,earliestExpiresAt:at},checkedAt:at,attemptedAt:at,checking:false,error:'실패',errorI18n:wire};
const shared = {available:true,state:'ready',detail:'가능',detailI18n:wire,logoutNote:'ok',logoutNoteI18n:wire,
  models:[model],limits,limitResetsAt:iso(3600000),checkedAt:at,login};
const info = {...shared,version:'1.0.0',minimumVersion:'0.1.0',account:{kind:'chatgpt',email:'a@example.invalid',plan:'pro'},
  defaultModel:'opus',capabilities,appLogin:true,loginCommand:'fixture',
  locate:{searched:'path',searchedI18n:[wire],lines:['line'],linesI18n:[wire],explicitUnusable:false,hideInstall:true,reveal:true},
  install:{jobId:'i',phase:'checking',action:'update',waitingFor:1,waitingTerminals:2,tail:'...',tailI18n:wire,tailBody:'body',tailNoteI18n:wire},
  source:{kind:'npm',label:'npm',labelI18n:wire,path:'/fake',update:{by:'app',command:'fake',selfUpdates:true}},
  latest:{version:'1.0.1',from:'npm',fromI18n:wire,checkedAt:at,problem:'test',problemI18n:wire,newer:true,compare:'newer'},
  binaryPath:{path:'/fake',from:'setting'},update:{ok:true,text:'ok',textI18n:wire,from:'1',to:'2',command:'fake',code:'updated'},
  versionFull:'1.0.0-alpha',channel:'alpha',sandbox:{state:'unchecked',cause:'other',text:'ok',textI18n:wire,commands:['fake']},
  accounts:[{...shared,id:'a',engine:'codex',name:'계정',createdAt:at,provider:{kind:'custom',baseUrl:'https://example.invalid',
    auth:'bearer',api:'responses',models:['opus'],needsKey:true},providerInvalid:true,creditUse:true,hasKey:true,authBusy:false,
    email:'a@example.invalid',plan:'pro',usedBy:1}]};
const old = {state:'ready',available:true,detail:'',minimumVersion:''};
const full = {...info,limits:{...limits,windows:[{...window,usedPercent:100}]}};
const acc = (id, data=info, extras={}) => ({id,info:data,name:id===undefined?'로그인':'계정 '+id,creditUse:false,...extras});
const base = [acc(undefined,full),acc('A'),acc('B',old)];
const kinds = ['chatgpt','claude','grok','none','api-key','bedrock','other',undefined];
const ids = [undefined,'A','B','default','gone',''];
const choice = (from,to,chat) => ({engine:'codex',toEngine:'claude',toModel:'다음',reason:'model-limit',credit:true,
  fromAccount:{id:from,name:'처음'},toAccount:{id:to,name:'끝'},scope:'Opus',allBlocked:true,resetAt:at,chatSwitched:chat||undefined});
function make(i,accounts,extra={}) {
  const engine=engines[i%10], stored=ids[i%6], current=ids[(i+1)%6];
  const prev=choice(stored,current,i%7!==2), next=choice(i%4?current:'other','C',i%8!==1);
  if(i%9===2) delete prev.toAccount;
  if(i%9===3) delete prev.fromAccount;
  if(i%9===4) delete next.fromAccount;
  return {engine,accounts,model:'opus',effort:'high',speed:'fast',preferredAccount:undefined,creditsAllowed:false,
    now,single:true,test:0,english:!!(Math.floor(i/10)%2),target:!!(Math.floor(i/20)%2),removed:!!(Math.floor(i/40)%2),
    stored,current:i%11?current:stored,prev:i%5?prev:undefined,next,...extra};
}
export function* cases() {
  let i=0;
  for(const engine of engines) for(const state of states) for(const kind of kinds) for(const preferredAccount of [undefined,'A','gone']) {
    const data={...info,state,account:kind?{...info.account,kind}:undefined};
    const a=acc('A',data,{blocked:i%13===0?'정지':'',blockedI18n:wire,creditUse:i%3===0,metered:i%11===0,absent:i%17===0});
    yield make(i++,[acc(undefined,full,{removed:i%7===0}),a,acc('B',old)],{engine,preferredAccount,creditsAllowed:i%2===0});
  }
  for(const checkedAt of [undefined,'', 'invalid',iso(-1800001),iso(-1800000),iso(-1799999),iso(1)]) {
    for(const attemptedAt of [undefined,'invalid',iso(-300001),iso(-300000),iso(-299999),iso(1)]) {
      for(const checking of [false,true]) for(const state of states) {
        const data={...info,state,limits:{...limits,checkedAt,attemptedAt,checking}};
        yield make(i++,[acc(undefined,old),acc('A',data)],{preferredAccount:'A'});
      }
    }
  }
  for(const id of ['primary','grok-free']) for(const usedPercent of [0,1.25,99.999,100]) {
    for(const resetsAt of [undefined,'bad',iso(-1),at,iso(1)]) for(const scope of [undefined,'','Opus','다른','한글']) {
      for(const state of ['ready','usage-limit']) {
        const w={...window,id,scope,usedPercent,resetsAt};
        const data={...info,state,limitResetsAt:resetsAt,limits:{...limits,windows:[w,{...w,id:'secondary',scope:'else'}]}};
        yield make(i++,[acc(undefined,data),acc('A',full)],{model:scope==='한글'?'한글':'opus'});
      }
    }
  }
  for(const test of [0,1,2]) for(const creditsAllowed of [false,true]) for(const single of [false,true]) {
    for(const preferredAccount of ids) for(const n of [1,2,3]) for(const removed of [true,false]) {
      yield make(i++,[acc(undefined,full,{removed,creditUse:true}),acc('A',old,{creditUse:true}),acc('',old,{name:''})].slice(0,n),
        {test,creditsAllowed,single,preferredAccount});
    }
  }
  for(const modelId of ['opus','opus[1m]','resolved','resolved[1M]','claude-opus-5-5','claude-sonnet-5-5','default','']) {
    for(const effort of [undefined,'','high','low']) for(const speed of [undefined,'','fast','slow']) {
      for(const models of [[],undefined,[model],[{...model,id:'default',label:'다른'}],[model,{...model,id:'resolved',speeds:[],efforts:[]}]]) {
        yield make(i++,[acc(undefined,{...full,models}),acc('A',old)],{engine:'claude',model:modelId,effort,speed});
      }
    }
  }
  for(const execution of [true,false]) for(const recovery of [true,false]) for(const runAs of [true,false])
    yield make(i++,base,{execution,recovery,runAs,legacy:true});
  for(const name of ['',undefined,'🐈\t서울\n','긴이름🐈'.repeat(4096)]) {
    yield make(i++,[acc(undefined,full,{name}),acc(name??'a',info,{name})],{legacy:true});
  }
  yield make(i++,[acc(undefined,old)],{legacy:true,effort:null,speed:undefined,model:'',next:{engine:'agy',reason:'limit'}});
  for(const credits of [undefined,{hasCredits:false,unlimited:true},{hasCredits:false,unlimited:false},limits.credits]) {
    const data={...full,limits:{...full.limits,credits}};
    yield make(i++,[acc(undefined,full),acc('A',data,{creditUse:true})],{creditsAllowed:true});
  }
  yield make(i++,[acc(undefined,full),...[1e-16,0].map((usedPercent,n)=>acc('tie'+n,
    {...info,limits:{...limits,windows:[{...window,usedPercent}]}}))]);
  for(const [id,scope] of [['K','k'],['İ','i\u0307'],['ΟΣ','ος'],['한글[1m]','한글'],['É','é']]) {
    for(const viaLabel of [true,false]) {
      const name=viaLabel?'custom':id;
      const data={...full,models:[{...model,id:name,label:viaLabel?id:'else'}],
        limits:{...limits,windows:[{...window,usedPercent:100,scope}]}};
      yield make(i++,[acc(undefined,data),acc('A',old)],{model:name});
    }
  }
}
