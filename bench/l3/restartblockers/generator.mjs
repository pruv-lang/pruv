import {cases as usage} from '../delegationusage/generator.mjs';

const at='2026-12-14T01:00:00Z';
const ask={id:'ask',next:'다음 🛰',reason:'reason',kind:'batch',afterWork:true,
  documents:[{path:'/demo/doc',name:'doc'}],askedAt:at,state:'pending',stateReason:'demo'};
const oldAsk={id:'old',next:'',documents:[],askedAt:at,state:'pending'};
const requestSource={message:{kind:'session',id:'s',title:'발신',senderTitle:'from',sessionId:'s'},
  result:[{kind:'delegation-result',id:'d',title:'결과'}]};
const attachments=[{id:'a',name:'synthetic',path:'/demo/a'}];
const wire={key:'demo',args:{}};
const queued={requestSource,id:'q',text:'보류',attachments,createdAt:at,sentFrom:'desktop',aiWritten:true,
  originApproval:'ask',state:'waiting',heldReason:'pause',heldReasonI18n:wire,omitMissingFolders:true,
  autoContinue:{of:'t',round:1,from:'p'},folderWait:true,mode:'execute',planOf:'t',reviseOf:'t',
  waitingFor:{sessionId:'s',memory:true,batchId:'b',title:'가🚀'.repeat(2048),titleI18n:wire,prep:true,
    stuck:'busy',stuckI18n:wire,admin:'check',engineUpdate:true,children:true},
  delivery:['d','notice'],continuation:'ask',heldFor:'t',chainHeld:true,budget:{id:'b'},budgetSize:'small',
  execution:{engine:'codex',model:'demo',effort:'high',account:'demo',mode:'execute'},
  startChoice:{engine:'codex'},noParentReport:true,parentReport:true,settingsTopic:'demo'};
const steer={requestSource,id:'st',text:'추가',createdAt:at,status:'accepted',delivery:['d','flying'],
  deliveryCut:true,attachments,sentFrom:'desktop',cut:{at},cancelled:true};
const turn={id:'target',status:'completed',createdAt:at,prompt:'',reply:'',progress:''};
const old={id:'old',title:'',projectPath:'/demo',createdAt:at,updatedAt:at,model:'demo',turns:[turn]};
const job=(id,extra={})=>({id,mode:'research',status:'completed',task:'## **제목**\nsecond',...extra});
const notice={status:'interrupted',restartNotice:true,interruption:'app-exit'};
const unknown={status:'unknown',unknownProcess:'gone'};
const q=(delivery,extra={})=>({id:'q',text:'',state:'pending',createdAt:at,delivery,...extra});
function row(delegations,queue,opts={}){
  return {s:{...old,delegations,queue},ask,known:[],noticed:delegations?.map(d=>d.id)??[],
    keys:[],escaped:[],...opts};
}
export function* cases(){
  const full=usage().next().value;
  const t={...full.turns[0],id:'target',status:'running',steers:[steer],restartAsk:oldAsk};
  const mixed=[full.delegations[0],job('flying'),job('notice',notice),job('gone',unknown),
    job('parked'),job('active',{status:'running'}),job('unsettled',{mode:'write',write:{attempts:[{}]}})];
  yield {...row(mixed),s:{...full,title:'하늘🪐'.repeat(2048),turns:[t],queue:[queued],delegations:mixed}};
  yield row(undefined,undefined,{ask:oldAsk});
  yield row([],[]);
  yield row([{id:'old',status:'interrupted'}],[q(undefined)],{ask:oldAsk});
  yield row([job('old',{status:'interrupted'})],[q(['old'],{state:'held'})]);
  yield row([job('a',{mode:'write',status:'interrupted'}),job('b',{status:'unknown'})]);
  const routes=[undefined,q(['d']),q(['d'],{state:'waiting'}),q(['d'],{state:'waiting',waitingFor:{stuck:'busy'}}),
    q(['d'],{state:'waiting',waitingFor:{stuck:''}}),q(['d'],{state:'held',heldFor:'t',chainHeld:true})];
  for(const status of ['running','completed','failed','timeout','stopped','unknown','interrupted'])
    for(const mode of ['research','generate','check','command','write'])
      for(const route of routes)
        for(const extra of [{},{origin:'direct'},{deliveryCanceled:true},{deliveredTurnId:'old'},
          {deliveredTurnId:'old',correctedAt:''},{deliveredTurnId:'old',correctedAt:at,correctionDeliveredTurnId:''},
          {restartNotice:true,interruption:'app-exit'},{unknownProcess:'gone'}])
          yield row([job('d',{status,mode,...extra})],route?[route]:undefined);
  for(const status of ['running','waiting-approval','stopping','completed','interrupted'])
    for(const st of ['sending','accepted','unknown','delivered'])
      for(const route of routes){
        const r=row([job('d'),job('old',{status:'interrupted'}),job('write',{mode:'write',deliveryCanceled:true})],route?[route]:[]);
        r.s.turns=[{...turn,status,steers:[{status:st,delivery:['d','old','write']},{status:'sending'}]}];
        yield r;
      }
  for(const write of [undefined,{attempts:[]},{attempts:[{}]},{attempts:[{},{resultUnknown:true}]},
    {outcome:{kind:'discarded'},attempts:[]},{outcome:{kind:'applied'},attempts:[{}]}])
    for(const status of ['running','completed','interrupted','unknown'])
      yield row([job('d',{mode:'write',status,write})],[q(['d'])]);
  for(const unknownProcess of [undefined,'alive','unchecked','gone'])
    for(const unknownReleasedAt of [undefined,'',at])
      for(const deliveredTurnId of [undefined,'','t'])
        yield row([job('d',{status:'unknown',unknownProcess,unknownReleasedAt,deliveredTurnId})]);
  const texts=['','  \n\t','\n\ufeff######\u3000**한글** 🚀\r\nother','####### text','1. **숫자**','* 강조',
    '> quote','-\u00a0abc','**','****a***','12.no','\u0085x\u0085','x'.repeat(59)+'🚀','가'.repeat(60),
    '가'.repeat(61),'🚀'.repeat(30),'🚀'.repeat(31),'📎긴 글'.repeat(2048),'a'.repeat(55)+'DEMOFORMMORE',
    '123. DEMOFORMFORMMORE / 가짜문자열 / aaaaabaaaaab','demo\\"quoted'];
  for(const task of texts) for(const result of [{},{result:''},{result:'부분'},{hasResult:true},{archived:{result:true}}]){
    const ds=[job('12345678-unknown',{...unknown,task,...result}),job('12345678-exit',{status:'interrupted',task,...result}),
      job('parked-long-id',{task})];
    yield row(ds,undefined,{keys:['DEMOFORM','FORMMORE','가짜문자열','aaaaab','demo"quoted'],escaped:['demo\\"quoted']});
  }
  for(const known of [[],['a'],['a','b','b']]) for(const next of ['','park','xxpark-longxx']) {
    const ds=[job('a',notice),job('b',unknown),job('park-long'),job('restored',{...notice,result:'again'})];
    const queue=[q(['a','b']),q(['a','keep','b','keep','a']),q(['a'],{text:'keep'}),q(['b'],{attachments}),
      q(['restored']),q(['park-long'],{state:'held'}),q(undefined,{text:'untouched'}),q([])];
    yield row(ds,queue,{known,noticed:['a','b','b','restored','park-long','missing'],ask:{...ask,next}});
  }
  yield row([job('x'),job('y'),job('x')],[q(['y','missing','x','x'])]);
  yield row([job('z',{...unknown,deliveredTurnId:'old',correctedAt:at}),job('a'),job('b',{mode:'write',
    deliveredTurnId:'old',correctedAt:at})],[q(['b','z','a'])]);
  yield row([job('d',notice)],[q(['d'])],{noticed:[]});
  const many=Array.from({length:64},(_,i)=>job('id-'+i,[notice,unknown,{status:'running'},{},{mode:'write'}][i%5]));
  const r=row(many,[q(many.slice(0,32).map(x=>x.id)),q(many.slice(20).map(x=>x.id),{state:'held'})]);
  r.s.turns=[{...turn,id:'before',restartAsk:oldAsk},turn,{...turn,id:'after'}];
  yield r;
}
