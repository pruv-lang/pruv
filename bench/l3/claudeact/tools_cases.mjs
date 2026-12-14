// Synthetic calls only. A call is data and is never sent to a server.
export function cases(labels) {
  const rows=[];
  const start=(name,id='u',note='note-1')=>['toolStart',{type:'tool_use',id,name,input:{}},note];
  const use=(name,input,id='u',note=undefined)=>['toolUse',{type:'tool_use',id,name,input},note];
  const result=(content,is_error=false,declined=false,id='u')=>['toolResult',
    {type:'tool_result',tool_use_id:id,is_error,content},{ignored:'fixture'},declined];
  const content=[{type:'text',text:'결과\nline 2'},{type:'image',data:'fixture'},null,{},7,{type:'text',text:''}];
  const long='글😃'.repeat(750);
  const inputs=[
    ['AskUserQuestion',{questions:[{question:'둘 중 하나?',header:'선택',multiSelect:false},{question:'second?'}]}],
    ['AskUserQuestion',{questions:[]}],['ExitPlanMode',{plan:'### plan'}],
    ['Task',{description:' **작업** ',prompt:'task text',subagent_type:'runner',model:'local'}],
    ['Agent',{prompt:'\n## **설명**\r\n'+long}],['Agent',{description:'',prompt:'empty description'}],
    ['TaskCreate',{subject:'write file',description:'different',activeForm:'running'}],
    ['TaskCreate',{description:'fallback'}],['TaskUpdate',{taskId:'3',status:'completed'}],
    ['TaskUpdate',{taskId:'4'}],
    ['TodoWrite',{todos:[{status:'completed',content:'done',activeForm:'finishing'},
      {status:'pending',content:'가나다'},{status:'in_progress',content:'working'},{status:'old',content:long}]}],
    ['TodoWrite',{todos:[]}],
    ['mcp__lair_app__delegate',{mode:'command',description:'  한 줄\nsecond',command:'not shown'}],
    ['mcp__lair_app__delegate',{mode:'command',description:'   ',command:' first\nsecond'}],
    ['mcp__lair_app__delegate',{mode:'research',task:'goal\nmore',returns:'short'}],
    ['mcp__lair_app__restart_and_continue',{reason:'  이유  ',next:'new request',kind:'batch'}],
    ['mcp__lair_app__restart_and_continue',{reason:' ',next:'  첫 줄\nnext\n'}],
    ['mcp__lair_app__run_app_action',{name:'request.secret-store',args:{value:'example',description:'copy example'}}],
    ['lair_app.run_app_action',{name:'request.sync-create',args:{passphrase:'sample'}}],
    ['run_app_action',{name:'unknown',args:{enabled:true}}],
    ['mcp__lair_app__browser_type',{tabId:'tab',text:'한글🙂',html:'html',ref:'r',extra:'not shown'}],
    ['mcp__lair_app__browser_evaluate',{tabId:'t',expression:'1'}],
    ['mcp__lair_app__browser_open',{url:'https://user@example.test/path?token=fixture#top',target:'chrome'}],
    ['mcp__lair_app__browser_fill',{fields:[{ref:'1',value:'한글'},{ref:'2',values:['a','b']}]}],
    ['mcp__lair_app__browser_drag',{from:{x:20,y:3},to:{ref:'r'}}],
    ['mcp__lair_app__browser_list',{candidates:true}],['mcp__fixture__name__more',{value:'😃',n:2}],
    ['mcp__noSuffix',{}],['mcp__server__',{}],['custom',{key:'a\0b',long,enabled:true}],['OldTool',undefined],
  ];
  for (const [name,args] of inputs) {
    rows.push([start(name),['tick',23],use(name,args),['tick',39],result(content),result('duplicate')]);
    rows.push([use(name,args,'u','note-2'),['tick',4],result('failed https://example.test/path?sig=fixture.',true)]);
    rows.push([start(name),result('declined',true,true),use(name,args)]);
    rows.push([start(name),start(name),use(name,args,'u','new'),use(name,{}),result(''),['close']]);
  }
  rows.push([result('orphan'),start('Task'),['close'],result('discarded')]);
  rows.push([start('Task',''),start('', 'x'),use('Task',{},'가'.repeat(201)),use('Agent',{},'😃'.repeat(100))]);
  rows.push([start('Agent'),['tick',29],use('TodoWrite',{todos:[]}),result('unused')]);
  rows.push([use('Other',{a:3},'a'),use('Agent',{prompt:'b'},'b'),['tick',203],result('b',false,false,'b'),result('a',false,false,'a')]);
  // Keep the six split-surrogate originals and add BMP-only controls at the same offsets.
  for (const index of [16,17,19,40,41,43]) {
    const copy=structuredClone(rows[index]);
    const args=copy.find(([api])=>api==='toolUse')[1].input;
    if (args.prompt) args.prompt=args.prompt.replaceAll('😃','가나');
    else args.todos.at(-1).content=args.todos.at(-1).content.replaceAll('😃','가나');
    rows.push(copy);
  }
  // Fill action name and last-component lookup cases from the complete data table.
  for (let i=0; i<labels.length; i+=100) {
    rows.push(labels.slice(i,i+100).map(([key],j)=>{
      const name=key.includes('.') ? key : 'fixture.'+key;
      const input={name:'\ufeff '+name+' \u3000',args:{}};
      return use('mcp__lair_app__run_app_action',input,'id'+j);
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
  // One projection per typed field. The ordered object is also provided to the generic display path.
  let now=1700000000000;
  push(events.filter(([m])=>m!=='tick').length);
  for (const [api,block={},note,declined] of events) {
    if (api==='tick') {now+=block;continue;}
    push({toolStart:0,toolUse:1,toolResult:2,close:3}[api]);
    text(api==='toolResult'?block.tool_use_id:block.id);text(block.name);
    text(note);push(now);
    const fields=block.input??{};
    text(fields.prompt);maybe(fields.description,text);maybe(fields.subject,text);text(fields.taskId);text(fields.status);
    text(fields.mode);text(fields.command);text(fields.task);text(fields.reason);text(fields.next);
    list(fields.questions??[],q=>text(q?.question));
    list(fields.todos??[],t=>{text(t.status);text(t.content);});
    input(block.input);
    maybe(typeof block.content==='string'?block.content:null,text);parts(block.content);
    push(+(block.is_error===true));push(+(declined===true));
  }
  return line.join(' ');
}
