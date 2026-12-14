// Collaboration display tests share the native lane's factory and clock.
export function cases() {
  const item = (fields,done=false,times={}) =>
    ['item',done?'item/completed':'item/started',{item:{id:'a',...fields},...times}];
  const call = (tool,fields={},done=false,times={}) =>
    item({type:'collabAgentToolCall',tool,...fields},done,times);
  const sub = (kind,fields={},done=false,times={}) =>
    item({type:'subAgentActivity',kind,agentThreadId:'x',agentPath:'/root/x',...fields},done,times);
  const child = (thread,model) => ['child',thread,model];
  const close = ['close'];
  const full = {prompt:'## **한글 제목**\r\n상세 😀',model:'demo',reasoningEffort:'high',
    receiverThreadIds:['x','y',null,1,'z'],agentsStates:{x:{status:'completed',message:'ok'},
    y:{status:'errored',message:'test'},z:{status:'running'}},senderThreadId:'root',status:'inProgress'};
  const out = [
    [],[close],[child('x','foo')],[close,sub('started')],
    [call('spawnAgent',full,false,{startedAtMs:21}),['tick',201],sub('started'),
      call('spawnAgent',{...full,status:'completed'},true,{completedAtMs:100}),sub('completed',{},true)],
    [child('x','demo'),child('x',''),sub('started'),child('x','new'),sub('completed'),sub('interacted')],
    [child('x','first'),child('y','second'),call('sendMessage',{receiverThreadIds:['x'],model:'third'}),
      sub('interacted',{agentThreadId:'y'}),sub('completed'),sub('started',{agentThreadId:'y'})],
    [child('x','model'),sub('started',{agentPath:''}),sub('started',{agentPath:'\n'})],
    [child('','empty'),sub('started',{agentThreadId:''})],
    [child('🌑'.repeat(101),'ignored'),sub('started',{agentThreadId:'🌑'.repeat(101)})],
    [call('wait',{id:'',receiverThreadIds:['x'],model:'no'}),sub('started')],
    [call('wait',{id:'a'.repeat(201)}),sub('started',{id:'a'.repeat(201)})],
    [sub('started',{},false,{completedAtMs:123}),sub('started',{},true,{startedAtMs:555,completedAtMs:456})],
    [sub('started',{agentPath:'/root'}),sub('started',{agentThreadId:'root'})],
    [call('wait',{id:'a:started'},false,{startedAtMs:1500}),sub('started',{},true)],
    [call('wait',{receiverThreadIds:['x'],model:'a'}),call('wait',{receiverThreadIds:['x']}),sub('interacted')],
    [call('wait',{receiverThreadIds:null}),sub('interacted',{agentThreadId:null})],
    [...Array.from({length:200},(_,i)=>child('id'+i,'m')), child('x','new'), sub('started'),
      child('id0','changed'),sub('completed',{agentThreadId:'id0'})],
    [...Array.from({length:202},(_,i)=>call('listAgents',{id:'entry'+i})),
      call('wait',{id:'entry200'}),call('wait',{id:'entry0'})],
  ];
  for (const tool of ['spawnAgent','sendInput','sendMessage','wait','closeAgent','resumeAgent',
      'interruptAgent','followupTask','listAgents','unknown','',undefined]) {
    for (const [prompt,model,reasoningEffort] of [['','',''],['','x',''],['','','high'],['','x','high'],
        ['  ','model','high'],['가나다 😀','model','high']]) {
      out.push([call(tool,{prompt,model,reasoningEffort})]);
    }
  }
  for (const kind of ['started','interacted','interrupted','completed','other','',undefined]) {
    out.push([sub(kind,{status:'failed'}),sub(kind,{status:'declined'},true)]);
  }
  for (const n of [299,300,301,1999,2000,2001,10000]) {
    const s='한'.repeat(n);
    out.push([call('spawnAgent',{prompt:s},true),sub('started',{agentPath:s})]);
  }
  for (const status of ['failed','interrupted','declined','inProgress','other']) {
    out.push([call('wait',{status},true,{startedAtMs:8640000000000000,completedAtMs:-10})]);
  }
  return out;
}
export function encode(events) {
  const a = [events.filter(e=>e[0]!=='tick').length];
  const hex = x => Buffer.from(typeof x === 'string' ? x : '').toString('hex');
  let now = 1700000000000;
  for (const [method,arg,p] of events) {
    if (method === 'tick') { now+=arg; continue; }
    const v = p?.item ?? {};
    const receivers = Array.isArray(v.receiverThreadIds) ? v.receiverThreadIds.filter(x=>typeof x==='string') : [];
    a.push(method==='item'?v.type:method,hex(v.id),Number(arg==='item/completed'),hex(v.status),now,
      p?.startedAtMs??'-',p?.completedAtMs??'-',hex(v.tool),hex(v.prompt),hex(method==='child'?p:v.model),
      hex(v.reasoningEffort),receivers.length,...receivers.map(hex),hex(method==='child'?arg:v.agentThreadId),
      hex(v.agentPath),hex(v.kind));
  }
  return a.join(' ');
}
