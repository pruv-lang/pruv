// Each sequence runs on a fresh Codex activity factory.
export function cases() {
  const start = (id, fields={}, times={}) => ['item','item/started',
    {...times, item:{type:'commandExecution',id, ...fields}}];
  const end = (id, fields={}, times={}) => ['item','item/completed',
    {...times, item:{type:'commandExecution',id, ...fields}}];
  const delta = (itemId,value) => ['commandOutput',{itemId,delta:value}];
  const tick = ms => ['tick',ms];
  const close = ['close'];
  const full = {
    command:'cat 원본', status:'inProgress', aggregatedOutput:'start output ignored', exitCode:0,
    durationMs:3.5, commandActions:[
      {type:'read',name:'두 문서',path:'문서.txt',command:'cat 문서.txt'},
      {type:'read',name:'duplicate',path:'문서.txt',command:'cat 문서.txt'},
      {type:'read',name:'other',path:'다른.txt',command:'cat 다른.txt'}
    ], cwd:'/base', processId:'proc', source:'agent', terminalInteraction:{processId:'proc',stdin:'hello'}
  };
  const rows = [
    [start('tail'),delta('tail','😀'+'x'.repeat(1999)),tick(200),end('tail')],
    [], [start('')], [end('')], [start('🌑'.repeat(100))], [start('🌑'.repeat(101))],
    [start('a'),end('a')], [end('b',{}, {completedAtMs:1000})],
    [start('c',full,{startedAtMs:777}),delta('c','한글'),tick(199),delta('c','!'),tick(1),
      end('c',{...full,status:'completed',aggregatedOutput:'최종 결과 ✓'},{startedAtMs:888,completedAtMs:999})],
    [delta('x','before'),start('x'),delta('x',''),delta('x','discard'),end('x',{aggregatedOutput:''}),
      delta('x','after'),tick(400)],
    [start('a'),start('b'),delta('b','1'),delta('a','2'),delta('b','3'),tick(202),
      delta('b','4'),tick(200),end('a'),end('b')],
    [start('x'),tick(399),delta('x','immediate'),delta('x','held'),close,tick(1000),end('x')],
    [start('x'),delta('x','a'),start('x'),delta('x','b'),tick(200),end('x'),start('x'),end('x')],
    [end('x',{status:'inProgress',aggregatedOutput:'old'}),delta('x','new'),tick(500),end('x')],
    [start('old',{command:'echo a'}),delta('old','abcd'),end('old',{exitCode:1})],
    [start('list',{commandActions:[{type:'listFiles',path:'/',command:'ls'}]})],
    [start('mixed',{command:'original',commandActions:[{type:'read',command:'x'},{type:'search'}]})],
    [start('missing',{command:'fallback',commandActions:[null,3,false,{}, {command:42}]})],
    [start('many',{commandActions:Array.from({length:26},(_,i)=>({type:'read',path:'path'+i,command:'show'}))})],
    [...Array.from({length:202},(_,i)=>start('id'+i)),end('id200'),delta('id201','ignored'),end('id0')],
  ];
  for (const status of [undefined,'completed','failed','interrupted','declined','other','inProgress']) {
    rows.push([start('status',{status}),delta('status','piece'),tick(200),end('status',{status})]);
  }
  for (const d of [-1,0,0.49999999999999994,0.5,3.75,77,9007199254740991,9007199254740992]) {
    rows.push([end('numbers',{exitCode:d,durationMs:d},{startedAtMs:777, completedAtMs:0})]);
  }
  for (const n of [0,1,299,300,301,1999,2000,2001,3999,4000,4001,10000]) {
    const s = '가'.repeat(n);
    rows.push([start('width',{command:s}),delta('width',s),tick(200),delta('width','끝'),end('width',{command:s})]);
  }
  for (const command of ['','ls','## **제목**\r\n본문','\n\n','echo "a"','claude -p hello',
      'function x { codex exec hi; }; echo no','env -S "codex exec"','sh -c "qwen -p foo"',
      '구분\u3000공백','**굵게**', 'emoji 🌑'.repeat(27)]) {
    rows.push([start('command',{command}),end('command',{command,aggregatedOutput:'결과'.repeat(1001)})]);
  }
  for (const command of ['rg','grep foo','EGREP Foo','Fgrep','AG','FiNdStR.EXE test','git grep x',
      'git Grep','git status','git\u00a0grep foo','/usr/local/bin/rg test','C:\\bin\\RG.EXE a',
      '"grep" a','\uFEFFgit grep x\u3000','sh -c "git grep foo"','bash -e -lc "rg x"',
      '"/Program Files/bash.exe" -c "grep x"', 'zsh -c "  rg q  "', 'pwsh -Command "rg x"',
      'zsh -x rg x', 'sh -c "sh -c rg"', 'env rg x','git', 'rg\nfoo','rg | wc','rg foo && cmd',
      'rg ${x}', 'grep $(abc)','rg < input','rg > output','rg a; echo b','rg `test`','', '  ']) {
    rows.push([end('search',{command,status:'failed',exitCode:1,
      commandActions:[{type:'search',query:'query',path:'root',command:'shown'}]})]);
  }
  return rows;
}

// Transport: one tab-delimited event list with UTF-8 text encoded as hexadecimal.
export function encode(events) {
  const fields = [events.length];
  let now = 1700000000000;
  const str = x => Buffer.from(typeof x === 'string' ? x : '').toString('hex');
  const opt = x => typeof x === 'string' ? str(x) : '-';
  const number = x => typeof x === 'number' && Number.isFinite(x) ? x : '-';
  for (const [method, arg, params] of events) {
    if (method === 'tick') now += arg;
    const item = params?.item ?? {};
    const parts = Array.isArray(item.commandActions)
      ? item.commandActions.filter(p=>p && typeof p === 'object' && !Array.isArray(p)) : [];
    fields.push(method === 'item' ? arg : method, now, str(item.id ?? arg?.itemId),
      str(item.command), str(item.status), opt(item.aggregatedOutput), str(arg?.delta),
      number(params?.startedAtMs),number(params?.completedAtMs),number(item.durationMs),
      number(item.exitCode),parts.length);
    for (const p of parts) fields.push(opt(p.type),opt(p.command),opt(p.path));
  }
  return fields.join('\t');
}
