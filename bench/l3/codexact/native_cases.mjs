// Typed fixture codec. Keep absent strings distinct from empty strings where the source uses ??.
const record = x => x && typeof x === 'object' && !Array.isArray(x) ? x : undefined;
const list = x => Array.isArray(x) ? x : [];
export function encode(events) {
  const parts = [events.length];
  const str = x => parts.push(Buffer.from(typeof x === 'string' ? x : '').toString('hex'));
  const opt = x => typeof x === 'string' ? str(x) : parts.push('-');
  const flag = x => parts.push(x ? 1 : 0);
  const ms = x => parts.push(Number.isSafeInteger(x) ? x : 0);
  const spawn = x => {
    flag(record(x));
    opt(x?.parent_thread_id);
    str(x?.parentThreadId);
    opt(x?.agent_path);
    opt(x?.agentPath);
  };
  for (const [method, id, value, done] of events) {
    const params = method === 'item' ? value : method === 'childThread' ? id : undefined;
    const obj = method === 'item' ? params.item : method === 'childThread' ? id : value;
    str(method);
    str(method === 'item' ? obj?.agentThreadId : id);
    str(obj?.id);
    str(obj?.type);
    str(obj?.kind);
    str(obj?.tool);
    str(method === 'item' ? obj?.prompt : method === 'childTurn' ? obj?.error?.message : obj?.text);
    str(obj?.phase);
    str(obj?.status);
    flag(done);
    str(method === 'child' ? value : obj?.model);
    str(obj?.reasoningEffort);
    str(obj?.agentPath);
    str(obj?.toModel);
    opt(obj?.parentThreadId);
    spawn(obj?.source?.subAgent?.thread_spawn);
    spawn(obj?.source?.sub_agent?.thread_spawn);
    ms(params?.startedAtMs);
    ms(params?.completedAtMs);
    const turns = list(obj?.data);
    parts.push(turns.length);
    for (const turn of turns) {
      const items = list(turn?.items);
      parts.push(items.length);
      for (const message of items) { str(message?.type); str(message?.phase); str(message?.text); }
    }
    const receivers = list(obj?.receiverThreadIds);
    parts.push(receivers.length);
    receivers.forEach(str);
    const states = Object.entries(record(obj?.agentsStates) ?? {});
    parts.push(states.length);
    for (const [thread, state] of states) { str(thread); str(state?.status); str(state?.message); }
  }
  return parts.join('\t');
}

const item = (value, startedAtMs=7, completedAtMs=9, done=true) =>
  ['item', done ? 'item/completed' : 'item/started', { item: { id:'call', ...value }, startedAtMs, completedAtMs }];
const sub = (kind, agentThreadId='x', agentPath='/root/한글') =>
  item({ type:'subAgentActivity', kind, agentThreadId, agentPath });
const collab = (tool, receiverThreadIds, agentsStates, more={}) =>
  item({ type:'collabAgentToolCall', tool, receiverThreadIds, agentsStates, ...more });
const wait = (status,message) => collab('wait',['x'],{x:{status,message}});
const thread = (id,parent='root') => ['childThread',{id,model:'set',reasoningEffort:'medium',startedAtMs:11,
  source:{subAgent:{thread_spawn:{parent_thread_id:parent,agent_path:'/root/a'}}}}];
const message = (text,phase='final_answer') => ['childMessage','x',{phase,text}];
const last = (...items) => ['childLastTurn','x',{data:[{items}]}];
const msg = (text,phase) => ({type:'agentMessage',text,phase});
const turn = (status,message) => ['childTurn','x',{status,error:{message}},true];
const start = ['childTurn','x',null,false];
const close = ['close'];

export function cases() {
  const rows = [
    [collab('spawnAgent',['x'],{}, {prompt:'x'.repeat(19999)+'🍀'}),
      message('x'.repeat(199999)+'🍀'),turn('failed','x'.repeat(499)+'🍀'),close],
    [], [close,close], [['child','x','hint'], close],
    [thread('x'),thread('x'),thread('y','x'),thread('z','other'),thread('root'),close,close,start],
    [thread('x','other'),sub('completed'),sub('started'),thread('x','other'),sub('interacted'),sub('interrupted'),close],
    [sub('started','root'),sub('started','other','/root'),sub('interacted'),sub('started'),sub('started'),sub('completed'),close],
    [collab('spawnAgent',['x','y'],{x:{status:'pendingInit'},y:{status:'running'}},
      {model:'M',reasoningEffort:'high',prompt:'\n서로 다른 지시문 👋'}),sub('started'),close],
    [collab('wait',[null,5,'x','x','y'],{x:{status:'completed',message:' ok '},y:{status:'errored',message:' failure '}}),close],
    [collab('spawnAgent',[],{}),collab('spawnAgent',null,null),item({type:'other'}),close],
    [sub('started'),['childRerouted','x',{toModel:'actual'}],['childRead','x',{id:'x',parentThreadId:'root',model:'cfg',reasoningEffort:'max'}],close],
    [['childRead','x',{id:'x',parentThreadId:'root'}],thread('x'),['childRead','x',{id:'y',parentThreadId:'root',model:'bad'}],
      ['childRead','x',{id:'x',parentThreadId:'other',model:'bad'}],['childRead','x',{id:'x',source:{sub_agent:{thread_spawn:{parentThreadId:'root'}}},model:'new'}]],
    [['childThread',{id:'old',agentPath:'fallback',source:{sub_agent:{thread_spawn:{parentThreadId:'root',agentPath:'old/path'}}}}],
      ['childThread',{id:'legacy',agentPath:'fallback',source:{sub_agent:{thread_spawn:{parentThreadId:'old'}}}}],close],
    [['childThread',{id:'x',source:{subAgent:{thread_spawn:{}},sub_agent:{thread_spawn:{parent_thread_id:'root'}}}}],close],
    [thread('x'),['childThread',{id:'x',agentPath:'fallback',source:{subAgent:{thread_spawn:{parent_thread_id:'',parentThreadId:'wrong',agent_path:'',agentPath:'wrong'}}}}],close],
    [start,start,turn('unknown','bad'),turn('failed','\ufeff 문제 \u3000'),turn('completed'),turn('interrupted','interrupted'),start,close],
    [turn('completed'),wait('shutdown'),wait('running'),wait('pendingInit'),start,wait('pendingInit'),close],
    [message('skip','commentary'),message(' \t\r\n '),message('  hi  '),message('hi'),last(msg('ignored')),close],
    [last(msg('not admitted')),start,last(msg('first'),msg('second'),msg('comment','commentary'),msg(''),null,{type:'note',text:'ignored'}),
      last(msg('third')),wait('completed','not used'),last(msg('ignored')),start,last(msg('again')),close],
    [wait('completed','result'),last(msg('fallback')),message('actual'),turn('failed','issue'),start,close],
    [thread('x'),['childLastTurn','x',{data:[null,{items:[msg('not first')]}]}],['childLastTurn','x',{}],close],
    [['child', ''],['childThread',null],['childRerouted','x',{}],['childRead','x',null],['childTurn','x',null,true],close],
    [collab('spawnAgent',Array.from({length:12},(_,i)=>String(i)),{}),['childRerouted','0',{toModel:'still active'}],close],
    [sub('started',''),sub('started','🙌'.repeat(100)),sub('started','🙌'.repeat(100)+'x'),close],
    [item({id:'a'.repeat(201),type:'subAgentActivity',kind:'started',agentThreadId:'x'}),close],
    [item({type:'subAgentActivity',kind:'started',agentThreadId:'x'},-1,0,false),close],
    [item({type:'collabAgentToolCall',receiverThreadIds:['x'],agentsStates:{x:{status:'completed'}}},8640000000000000,8640000000000000)],
    [collab('spawnAgent',['x'],{}, {prompt:'🍀'.repeat(10001)}),turn('failed','가'.repeat(501)),close],
    [message('🍀'.repeat(100001)),message('짧은 답'),close],
    [start,last(msg('한'.repeat(200001))),message('한'.repeat(200000)),close],
  ];
  for (const state of ['pendingInit','running','completed','errored','interrupted','shutdown','unknown']) {
    for (const next of ['pendingInit','running','completed','errored','interrupted','shutdown','unknown']) {
      rows.push([wait(state,'  에이전트 👋  '),wait(next,'again'),wait(next,'again'),close]);
    }
  }
  for (const tool of ['spawnAgent','sendInput','sendMessage','wait','closeAgent','resumeAgent','interruptAgent','followupTask','listAgents','unknown']) {
    rows.push([collab(tool,['x'],{x:{status:'running'}},{model:'m',reasoningEffort:'low',prompt:'p'}),sub('started'),turn('completed'),close]);
  }
  return rows;
}
