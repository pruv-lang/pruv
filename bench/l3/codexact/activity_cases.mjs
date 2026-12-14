// Fixture timestamps are explicit clock inputs. Nothing schedules a real timeout.
export function cases() {
  const item = (type,id,data,done=false,extra={}) =>
    ['item', done ? 'item/completed':'item/started', {item:{type,id,...data},...extra}];
  const note = (text,done=false,id='n',extra={}) =>
    item('agentMessage',id,{phase:'commentary',text},done,extra);
  const delta = (delta,itemId='n')=>['messageDelta',{itemId,delta}];
  const summary = (delta,summaryIndex=0)=>['reasoningSummary',{itemId:'r',delta,summaryIndex}];
  const reasoning = (summary,done=true)=>item('reasoning','r',{summary},done);
  const tick = n=>['tick',n], close=['close'];
  const pending=Array.from({length:1000},(_,i)=>['reasoningSummary',{itemId:'hold'+i,delta:' ',summaryIndex:0}]);
  const split = ' '.repeat(3999)+'😀';
  const data = [
    [note(''),delta(split),delta('!'),tick(200),close],
    [note(''),delta(split),note('x'.repeat(3999)),delta('!'),tick(200),close],
    [note('x'+' '.repeat(3998)+'😀'),delta('!'),delta('x'),tick(200),close],
    [summary(split),summary('!'),summary('next',1),tick(200),reasoning([])],
    [note(''),note('second',false,'n2'),delta('first'),close],
    [summary('',0),tick(200),summary('first'),tick(200),reasoning([])],
    [...pending,summary('ignored'),item('reasoning','hold3',{summary:[]},true),tick(300),summary('visible')],
    [...Array.from({length:10000},(_,i)=>note('',false,'hold'+i)),note(''),delta('hidden'),close],
    [note('a'),tick(50),note('b',false,'n2'),delta('!', 'n2'),delta('!'),tick(200),close],
    [note(' '.repeat(4000)+'x'),delta('y'),tick(210),close],
    [], [close], [note('안녕'),delta('!'),close], [delta('orphan')],
    [item('agentMessage','n',{phase:'final_answer',text:'not shown'}),delta('x')],
    [note('a',false,'n',{startedAtMs:123}),tick(100),delta('b'),tick(99),delta('c'),tick(1),
      note('abc',true,'n',{completedAtMs:456}),delta('ignored'),close],
    [note('draft'),delta(' x'),note('short'),note('final',true),tick(201)],
    [note(''),delta('  '),delta('ok'),delta(' x'),tick(220),close],
    [note('   '),note('ok',true)], [note('x',true,'n',{completedAtMs:777})],
    [summary('late',3),summary('early'),tick(200),reasoning([])],
    [summary('a'),summary('b'),reasoning(['changed',null,'','two']),tick(222)],
    [summary('unfinished'),summary(' discarded'),close,tick(201)],
    [reasoning([],false),summary('text'),reasoning([''])],
    [summary('bad',-1),summary('bad',101),summary('bad',0.3),summary('last',100)],
    [note('x'),summary('y'),summary('z'),delta('q'),tick(200),close],
    [note('a'),close,close,note('b')],
    [note('x',false,''),note('x',true,'😀'.repeat(101))],
    [...Array.from({length:202},(_,i)=>note('line',true,'n'+i)),note('repeat',true,'n201'),note('overwrite',true,'n0')]];
  for(const text of ['', ' ', '가😀', '## **title**\r\nbody', '\uFEFF가\u3000', '한'.repeat(300),
      '한'.repeat(301),'a…', '한'.repeat(2000),'a'.repeat(2001),'😀'.repeat(3500), '\0"\\\t\r\n']) {
    data.push([note(text),close], [note(''),delta(text),delta('!'),tick(200),close],
      [reasoning([text])], [summary(text),summary('!'),tick(200),reasoning([])]);
  }
  return data;
}
export function encode(events) {
  const a=[events.length], hex=x=>Buffer.from(typeof x==='string'?x:'').toString('hex');
  let now=1700000000000;
  for (const [method,arg,params] of events) {
    if(method==='tick') now+=arg;
    const p=method==='item'?params:arg??{}, v=p.item??{};
    const op=method==='item'?(v.type==='agentMessage'?'note':'reason'):method;
    const parts=Array.isArray(v.summary)?v.summary.filter(x=>typeof x==='string'):[];
    a.push(op,hex(v.id??p.itemId),hex(v.phase),hex(v.text??p.delta),parts.length,...parts.map(hex),
      Number.isSafeInteger(p.summaryIndex)?p.summaryIndex:-1,+(arg==='item/completed'),now,p.startedAtMs??-1,p.completedAtMs??0);
  }
  return a.join(' ');
}
