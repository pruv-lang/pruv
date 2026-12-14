// Synthetic calls only. A call is data and is never sent to a server.
export function cases(labels) {
  const rows = [];
  const event = (item, done=true, failure=undefined, timing={startedAtMs:101,completedAtMs:204}) =>
    ['item', done?'item/completed':'item/started', {threadId:'root',turnId:'t',...timing,item},failure];
  const dynamic = (tool,args,extra={}) => ({type:'dynamicToolCall',id:'dynamic', tool,arguments:args,...extra});
  const parts = [{type:'text',text:'한글\n\"quote\" 😃'},{type:'image',data:'not-image'},null,42,{},{type:'text',text:''}];
  const mcp = {id:'mcp',type:'mcpToolCall',server:'workspace',tool:'lookup',arguments:{s:'hello',ok:true,id:42,n:null,items:['a','b']},
    status:'completed',durationMs:15.5,result:{content:parts,structuredContent:{kind:'ignored'}},error:{message:'실패'}};
  const full = dynamic('lookup',{title:'가나다', nested:{a:6,b:'test',ok:false}},{
    namespace:'fixture',success:false,status:'failed',durationMs:900.6,contentItems:parts,error:{message:'failure'}});
  for (const item of [mcp,full]) {
    rows.push([event({...item,status:'inProgress'},false),event(item,true,undefined,{startedAtMs:999,completedAtMs:5533})]);
    rows.push([event({...item,error:undefined})]);
    rows.push([event({...item,id:'',error:undefined}),event({...item,id:'🍀'.repeat(101)}),event({...item,id:'가'.repeat(200)})]);
    rows.push([event(item,false,undefined,{}),['close'],event(item)]);
    rows.push([event({...item,arguments:'raw\nstring',durationMs:-99,error:undefined,status:'interrupted',success:true},true,undefined,{completedAtMs:441})]);
    rows.push([event({...item,arguments:null,tool:'긴'.repeat(500),durationMs:0,success:true,status:'declined'},true,undefined,{startedAtMs:0,completedAtMs:-2})]);
    rows.push([event({type:item.type,id:'old'})]);
    rows.push([event({...item,arguments:{empty:'',control:'\0\r\n\t\\',long:'🍀가'.repeat(850)}})]);
  }
  rows.push([event({...mcp,error:undefined,tool:'browser_type',arguments:{text:'pass-through'}})]);
  rows.push([event({...full,arguments:{},namespace:'',success:true,status:'inProgress',error:{message:''}})]);
  rows.push([event(full,true,{ko:'안 됨',en:'cannot proceed'})]);
  rows.push([event({...full,arguments:'',contentItems:[],error:undefined},true,{ko:'가',en:'b'.repeat(2001)})]);
  rows.push([event({...full,arguments:'',contentItems:[],error:undefined},true,{ko:'same',en:'same'})]);
  rows.push([event(dynamic('browser_handoff',{tabId:'t',reason:'x'.repeat(299)+'😃'}))]);
  const inputs = {
    list:{candidates:true}, open:{url:'https://user:demo@example.test/path?token=fixture&other=7#top',keep:true,target:'lair',browserId:'b'},
    navigate:{tabId:'t',url:'https://example.test',action:'back'}, read:{tabId:'t',mode:'tree',offset:7,whole:true,ref:'r',selector:'a'},
    click:{tabId:'t',ref:'r',selector:'div',x:7,y:9,button:'left',double:true},
    type:{tabId:'t',ref:'r',text:'한😃',html:'x',submit:true,paste:false}, press:{tabId:'t',key:'Enter'},
    dialog:{tabId:'t',accept:true,text:'한'}, screenshot:{tabId:'t',boardId:'board'}, console:{tabId:'t',devtools:false},
    hover:{tabId:'t',ref:'r',selector:'div'},scroll:{tabId:'t',ref:'r',direction:'down',pages:1},
    fill:{tabId:'t',fields:[{value:'예시',ref:'r',ignored:false},{values:['a','b'],ref:'r2'},{ref:'r3',value:5}]},
    upload:{tabId:'t',ref:'r',paths:['path']},network:{tabId:'t',requestId:'r',failedOnly:true,contains:'abc',all:false},
    wait:{tabId:'t',text:'wait',selector:'x',ref:'r',gone:true,seconds:4},close:{tabId:'t'},resize:{tabId:'t',width:'phone'},
    handoff:{tabId:'t',reason:'x'.repeat(301)},evaluate:{tabId:'t',expression:'1 + 1'},
    drag:{tabId:'t',from:{x:1,y:2,ref:'r'},to:{selector:'x',y:3}},downloads:{wait:15,cancel:false,tabId:'t'},
    logins:{tabId:'t'},fill_login:{tabId:'t',id:'demo',part:'login'},profiles:{tabId:'t'},cookies:{tabId:'t'},
    clear_site_data:{tabId:'t',kinds:['storage']},fill_profile:{tabId:'t',id:'p',section:2},run:{steps:[{tool:'browser_list'}],tabId:'t'},
  };
  for (const [op,args] of Object.entries(inputs)) {
    const item = dynamic('browser_'+op,args,{contentItems:[{text:'See https://example.test/path?key=fixture.'}],success:true});
    rows.push([event(item,false),event(item)]);
    rows.push([event({...item,arguments:{...args,extra:'hidden'},success:false,namespace:'custom'},true,{ko:'실패',en:'failed'})]);
  }
  rows.push([event(dynamic('browser_evaluate',{}, {success:false}),true,{ko:'이 글은 쓰지 않음',en:'ignored'})]);
  rows.push([event(dynamic('browser_open',{url:'not a URL',a:42,b:8}))]);
  rows.push([event(dynamic('browser_type',{text:null,html:false,ref:'r'}))]);
  for (const [name,args] of [
    ['request.secret-store',{value:'sample',note:'copy sample'}],['request.sync-create',{passphrase:'sample'}],
    ['request.account-login',{code:'sample'}],['app.remote-connect',{code:'sample',password:'demo'}],['unknown',{ok:true}],
  ]) {
    const input={name,args,description:'sample note'};
    rows.push([event(dynamic('run_app_action',input,{namespace:'lair_app',success:false}),true,{ko:'오류',en:'failure'})]);
    rows.push([event({...mcp,server:'lair_app',tool:'run_app_action',arguments:input,error:undefined})]);
  }
  rows.push([event(dynamic('run_app_action',{plan:null,name:'request.sync-create'}))]);
  // Fill action name and last-component lookup cases from the complete data table.
  for (let i=0; i<labels.length; i+=100) {
    rows.push(labels.slice(i,i+100).map(([key],j)=>{
      const name=key.includes('.') ? key : 'fixture.'+key;
      const input={name:'\ufeff '+name+' \u3000',args:{}};
      return event(dynamic('run_app_action',input,{id:'id'+j,namespace:'lair_app'}));
    }));
  }
  return rows;
}

export function encode(events,labels) {
  const line=[];
  const push=v=>line.push(String(v)), text=v=>push(Buffer.from(typeof v==='string'?v:'').toString('hex'));
  const maybe=(v,emit)=>{if (v===undefined || v===null) push(0);else {push(1);emit(v);}};
  const list=(xs,emit)=>{push(xs.length);for(const x of xs)emit(x);};
  const object=v=>!!v && typeof v==='object' && !Array.isArray(v);
  const scalar=v=>{
    if (typeof v==='string') {push(1);text(v);}
    else if (Number.isSafeInteger(v)) {push(2);push(v);}
    else if (typeof v==='boolean') {push(3);push(+v);}
    else if (Array.isArray(v) && v.every(x=>typeof x==='string')) {push(4);list(v,text);}
    else if (v===null) push(0);
    else throw new Error('Unsupported tool scalar');
  };
  const record=obj=>list(Object.entries(obj),([k,v])=>{text(k);scalar(v);});
  const input=v=>{
    if (v===undefined || v===null) push(0);
    else if (!object(v)) {push(1);scalar(v);}
    else {
      push(2);list(Object.entries(v),([k,x])=>{
        text(k);
        if(object(x)) {push(1);record(x);}
        else if(Array.isArray(x) && x.length>0 && x.every(object)) {push(2);list(x,record);}
        else {push(0);scalar(x);}
      });
    }
  };
  const parts=xs=>list(Array.isArray(xs)?xs.filter(object):[],v=>{
    maybe(typeof v.text==='string'?v.text:null,text);maybe(typeof v.type==='string'?v.type:null,text);
  });
  list(labels,l=>l.forEach(text));
  list(events,([api,method,params={},failure])=>{
    const item=params.item??{};
    push(api==='close'?2:method==='item/completed'?1:0);push(+(item.type==='dynamicToolCall'));text(item.id);
    maybe(params.startedAtMs,push);maybe(params.completedAtMs,push);maybe(item.durationMs,push);
    text(item.status);text(item.server);maybe(item.namespace,text);text(item.tool);maybe(item.success,x=>push(+x));
    input(item.arguments);parts(item.result?.content);parts(item.contentItems);maybe(item.error?.message,text);
    maybe(failure,f=>{text(f.ko);text(f.en);});
  });
  return line.join(' ');
}
