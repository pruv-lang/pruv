export function cases(){
  const plan=(explanation,plan=[])=>['plan',{explanation,plan}];
  const retry=message=>['retry',{willRetry:true,error:{message}}];
  const route=(toModel,fromModel,reason)=>['rerouted',{toModel,fromModel,reason}];
  const steps=['completed','inProgress','pending','unknown'].map((status,i)=>({status,step:'단계 '+i}));
  const many=Array.from({length:202},()=>retry('again'));
  const rows=[[],[plan(),['tick',300],plan('next',steps)],
    [route(''),['retry',{willRetry:false}],retry('x'),route('new'),['close'],plan()],
    [...many,plan(),plan()],[plan(),...many,plan('kept')],[plan('test',[{},null])]];
  for(const s of ['',' ', '한글😀', '## **a**\r\nsecond','\uFEFFa\u3000','x'.repeat(301),'한'.repeat(2200)]) {
    rows.push([retry(s),route('new','old',s),route('new','',s)], [plan(s,steps)], [route(s,s),retry(s)]);
  }
  return rows;
}
export function encode(events){
  const a=[events.length], hex=x=>Buffer.from(x??'').toString('hex');
  let now=1700000000000;
  for(const [method,p={}] of events) {
    if(method==='tick') {now+=p;a[0]--;continue;}
    const steps=(p.plan??[]).filter(x=>x && typeof x==='object');
    a.push(method,now,steps.length,...steps.flatMap(x=>[hex(x.status),hex(x.step)]),
      hex(p.explanation),+(p.willRetry===true),hex(p.error?.message),hex(p.fromModel),hex(p.toModel),hex(p.reason));
  }
  return a.join(' ');
}
