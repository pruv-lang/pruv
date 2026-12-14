import { contractEvents } from '../codexact/contract_cases.mjs';
export function cases() {
  const think=(id,done)=>['thinking',id,done], note=(id,body)=>['note',id,body],
    notice=(title,wire)=>['notice',title,wire], tick=ms=>['tick',ms], close=['close'];
  const start=(name,id='w')=>['toolStart',{id,name},'note1'];
  const use=(name,input,id='w')=>['toolUse',{id,name,input}];
  const result=(detail,content='',is_error=false,declined=false,id='w')=>
    ['toolResult',{tool_use_id:id,content,is_error},detail,declined];
  const fetch='WebFetch',search='WebSearch',url='https://example.org/한글';
  const group={tool_use_id:'1',content:[{}, {url,title:'예시'}, {url:'https://example.org/2'},null]};
  const data=[[],[close,notice('ignore')],[think('a',true),think('a',false),tick(2),think('a',true)],
    [note('a',''),tick(50),note('a','  첫 줄\n본문'),tick(500),note('a','changed'),notice('  ## hi  ')],
    [notice('wire',{key:'wireWork.activity.stepsDone',args:{done:3,total:5}}),notice('x',{key:'wireWork.activity.thinking'})],
    [start(search),tick(56),use(search,{query:'뉴스'}),tick(123),result({query:'뉴스',results:[group,'요약',group]}),result({})],
    [start(fetch),result({code:200})],[use(fetch,{}),result({})],
    [result({}),use(search,{query:'x'}),use(search,{query:'ignored'}),result({results:[]},'',false,true)],
    [start(search),start(search),use(fetch,{url}),result({code:404,url:url+'/other',codeText:'Not found'})],
    [use(search,{query:'x'}),result(undefined,[{text:'Error: '},{type:'image'},{text:'details'}],true)],
    [use(search,{query:'x'}),result({results:[{content:[]},null]})],
    [use(search,{},'a'.repeat(201)),start(fetch,'')], [use(fetch,{url}),tick(-20),result({code:200})],
    [...Array.from({length:202},(_,i)=>note('n'+i,'note')),note('n200','again'),think('n1',false),use(search,{query:'late'}),result({results:[group]})]];
  for(const detail of [undefined,{}, {code:302,url},{code:404},{code:401,codeText:'한글'.repeat(200)},
      {code:200,url:url+'/final'},{code:1.5},{code:'500'}]) {
    data.push([use(fetch,{url}),tick(200),result(detail)]);
  }
  for(const s of ['', ' ', '한글😀','\ufeff## **one**\r\ntwo','x'.repeat(300),'x'.repeat(301),
      '😀'.repeat(1800),'a'.repeat(2001),'a\0b\t']) {
    data.push([note('test',s),notice(s)], [use(search,{query:s}),result(undefined)],
      [use(fetch,{url}),result(null,'Error:　'+s,true)], [use(search,{query:s}),result(null,s,true,true)]);
  }
  for (const record of contractEvents()) {
    data.push([think('thinking',false),['toolResult',record,undefined,false],think('thinking',true)]);
  }
  return data;
}
export function encode(events) {
  const hex=x=>Buffer.from(typeof x==='string'?x:'').toString('hex');
  const opt=x=>typeof x==='string'?hex(x):'-';
  const a=[events.length];
  let now=1700000000000;
  for(const [method,v,p,q] of events) {
    if(method==='tick'){now+=v;a[0]--;continue;}
    const obj=typeof v==='object'?v:{}, input=obj.input??{}, detail=method==='toolResult'?p:null;
    const args=Object.entries(p?.args??{}), parts=Array.isArray(obj.content)?obj.content:[], groups=Array.isArray(detail?.results)?detail.results:[];
    a.push(method,hex(method==='notice'?'':obj.id??obj.tool_use_id??v),now,+(method==='thinking'&&p===true),
      hex(method==='notice'?v:method==='note'?p:obj.content),hex(p?.key),args.length);
    for(const [key,val] of args) a.push(hex(key),hex(val),Number.isSafeInteger(val)?val:'-');
    a.push(hex(obj.name),hex(method==='toolStart'||method==='toolUse'?p:''),hex(input.query),hex(input.url),
      +(obj.is_error===true),+(q===true),parts.length);
    for(const part of parts) a.push(opt(part?.text),opt(part?.type));
    a.push(+!!detail,+Array.isArray(detail?.results),groups.length);
    for(const group of groups) {
      const content=Array.isArray(group?.content)?group.content:[];
      a.push(content.length,...content.flatMap(hit=>[hex(hit?.url),hex(hit?.title)]));
    }
    a.push(Number.isSafeInteger(detail?.code)?detail.code:'-',hex(detail?.codeText),hex(detail?.url));
  }
  return a.join(' ');
}
