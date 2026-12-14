// All fixtures are synthetic. An undefined member models a missing JSON key.
const range = (n, f) => Array.from({length:n}, (_,i)=>f(i));
const bad = [undefined, null, false, 0, {}, [], '', '  ', '한글', '🧩'.repeat(2001)];
const edge = n => [n-1,n,n+1].flatMap(m=>['한'.repeat(m),'🙂'.repeat(m>>1)+'a'.repeat(m%2)]);
const spaces = ['\t\r\n', '\ufeff', '\u0085', '\u00a0\u2028\u3000', '\u200b', '\0', ' e\u0301 '];
const option = i => ({label:'선택 '+i,description:i?'설명🙂':''});
const question = i => ({question:'어느 쪽? '+i,header:'주제',multiSelect:i%2===0,options:range(2,option)});
const pairs = [{const:'',title:'빈 값'},{const:'둘',title:''},{const:'🙂',title:'face'}];
const props = {
  '동의':{type:'boolean',default:false},
  n:{type:'number',minimum:-1.25,maximum:12.5,default:0.5},
  i:{type:'integer',minimum:5,maximum:1,default:0},
  s:{type:'string',minLength:1,maxLength:42,format:'email',default:''},
  e:{type:'string',enum:['가','나','다'],enumNames:['A','','C'],default:'가'},
  o:{type:'string',oneOf:pairs,default:'🙂'},
  m:{type:'array',items:{anyOf:pairs},minItems:0,maxItems:2,default:['둘','']},
  a:{type:'array',items:{type:'string',enum:['one','two']},default:[]}
};
for(const [key,v] of Object.entries(props)) Object.assign(v,{title:key==='i'?'  ':'title '+key,description:'설명 '+key});
const schema = (properties,required=[])=>({$schema:'urn:test',type:'object',properties,required});
const fields = [
  {type:'boolean',default:false}, {type:'number',minimum:-0.5,maximum:1.5,default:0},
  {type:'integer',minimum:0,maximum:5,default:2},
  {type:'string',format:'date-time',minLength:0,maxLength:50,default:''},
  {type:'select',options:pairs.map(p=>({value:p.const,label:p.title})),default:'둘'},
  {type:'multiselect',options:pairs.map(p=>({value:p.const,label:p.title})),minItems:0,maxItems:3,default:['🙂']}
].map((f,i)=>({...f,name:'항목'+i,label:'label '+i,description:'help',required:i%2===1}));
const base = {serverName:'테스트',message:'요청할게🙂'};
const form = fields=>({...base,mode:'form',fields});
const url = {...base,mode:'url',url:'https://example.invalid/실험',elicitationId:'id'};
const unsupported = {...base,mode:'unsupported'};
const obj = (n,f)=>Object.fromEntries(range(n,i=>['k'+i,f(i)]));
function* mutations(o) {
  for(const key of Object.keys(o)) for(const v of bad) yield {...o,[key]:v};
  yield {...o,unknown:{deep:[1,2,3]}};
}
export function* cases() {
  for(const v of [...bad.slice(1), ...spaces, true, -2.5, [], [null], {a:1}]) {
    for(const id of ['P','Q','S','E']) yield [id,v];
    yield ['A',v,[question(0)]];
  }
  for(let n=0;n<=5;n++){
    const qs=range(n,question);
    const a=Object.fromEntries(qs.map(q=>[q.question,'답 '+q.question]));
    yield ['Q',qs];
    yield ['Q',[{...question(0),options:range(n,option)}]];
    yield ['Q',[...qs,question(0)]];
    yield ['A',a,qs];
    yield ['A',{...a,extra:'답'},qs];
    const rev=Object.fromEntries(Object.entries(a).reverse());
    yield ['M',a,rev];
    yield ['M',a,{...rev,[question(0).question]:'다름'}];
    yield ['M',a,undefined];
  }
  yield ['M',undefined,undefined];
  yield ['M',undefined,{}];
  for(const key of ['__proto__','constructor','prototype','',...spaces,...edge(2000)]){
    yield ['M',{[key]:'x','한':'🙂'},{'한':'🙂',[key]:'x'}];
    yield ['A',{[key]:'yes'},[{...question(0),question:key}]];
  }
  for(const v of [...bad,...spaces,...edge(4000)]) {
    yield ['A',{[question(0).question]:v},[question(0)]];
    yield ['A',{[question(0).question]:v,extra:1},[question(0),question(0)]];
  }
  for(const q of mutations(question(0))) yield ['Q',[q]];
  for(const o of mutations(option(1))) yield ['Q',[{...question(0),options:[option(0),o]}]];
  for(const [k,n] of Object.entries({question:2000,header:60,label:200,description:1000})){
    for(const v of [...spaces,...edge(n)]) {
      const q=question(1);
      if(k in q) q[k]=v; else q.options[0][k]=v;
      yield ['Q',[question(0),q]];
    }
  }
  yield ['S',schema(props,Object.keys(props))];
  yield ['S',{type:'object',properties:{old:{type:'string',enum:['A','B']}}}];
  yield ['S',schema({'9':props.i,'2':props.n,b:props.s,a:props.o},['b','b'])];
  for(const s of mutations(schema(props,['n','동의']))) yield ['S',s];
  for(const req of [[null],['missing'],['n',1],['n','n'],[],['동의']]) yield ['S',schema(props,req)];
  for(const v of edge(500)) yield ['S',{...schema({}),$schema:v}];
  for(const name of ['__proto__','prototype','constructor','',...spaces,...edge(200),...range(32,i=>'a'+String.fromCharCode(i)+'b'),'a\x7f']){
    yield ['S',schema({[name]:props.n})];
    yield ['E',form([{...fields[0],name}])];
  }
  for(const n of [0,1,49,50,51]){
    yield ['S',schema(obj(n,()=>props.s))];
    yield ['E',form(range(n,i=>({...fields[0],name:'f'+i})))];
  }
  for(const n of [0,1,99,100,101]){
    const values=range(n,String);
    yield ['S',schema({x:{type:'string',enum:values}})];
    yield ['S',schema({x:{type:'array',items:{anyOf:values.map(v=>({const:v,title:''}))}}})];
  }
  for(const f of Object.values(props)){
    for(const raw of [f,...mutations(f)]) yield ['S',schema({x:raw})];
    for(const [k,n] of [['title',500],['description',4000]]) {
      for(const v of [...spaces,...edge(n)]) yield ['S',schema({x:{...f,[k]:v}})];
    }
    for(const k of ['minLength','maxLength','minItems','maxItems','minimum','maximum','default']){
      for(const v of [-1,0,0.5,1,Number.MAX_SAFE_INTEGER,2**53,1e100]) yield ['S',schema({x:{...f,[k]:v}})];
    }
  }
  for(const v of [...bad,...edge(500),'date','date-time','uri','email','time',...edge(4000)]){
    for(const raw of [
      {type:'string',format:v},{type:'string',default:v},{type:'string',enum:[v]},
      {type:'string',enum:['a'],enumNames:[v]},{type:'string',oneOf:[{const:'x',title:v}]},
      {type:'array',items:{anyOf:[{const:v,title:''}]}},{...props.a,default:[v]},
      {...props.a,items:{type:'string',enum:[v]}},{...props.m,items:{anyOf:[v]}}
    ]) yield ['S',schema({x:raw})];
  }
  for(const raw of [null,[],{},...mutations(props.m.items),{type:'object',properties:props},
      {...props.o,oneOf:[{...pairs[0],extra:1}]},{...props.o,oneOf:[pairs[0],pairs[0]]},
      {...props.e,enumNames:['a']},{...props.e,enum:['가','가','다']},{...props.m,default:['둘','둘']},
      {...props.m,items:{anyOf:pairs,type:'string'}},{...props.a,items:{type:'array',items:props.s}}])
    yield ['S',schema({first:props.n,last:raw})];
  for(const sample of [url,form(fields),unsupported]){
    yield ['E',sample];
    for(const v of mutations(sample)) yield ['E',v];
    for(const [k,n] of [['serverName',200],['message',4000],['url',4096],['elicitationId',500]]){
      for(const v of [...spaces,...edge(n)]) yield ['E',{...sample,[k]:v}];
    }
  }
  yield ['E',form([{name:'old'}])];
  yield ['E',form([{...fields[0],default:'bad'},fields[0]])];
  yield ['E',form([fields[0],{...fields[0],default:'bad'}])];
  for(const f of fields){
    for(const v of mutations(f)) yield ['E',form([v])];
    for(const v of mutations({value:'둘',label:'두 번째'})) yield ['E',form([{...f,options:[v]}])];
  }
  for(const v of [null,0,'x',{},[],{name:1},{name:null},{name:[],required:true},
      {...fields[4],options:[null]}, {...fields[5],options:[1]}]) yield ['E',form([v])];
  // Stable locale sorting ties these distinct keys. Compare exact map keys instead.
  yield ['M',{'é':'a','e\u0301':'b'},{'e\u0301':'b','é':'a'}];
}

// Representative successful events in harness order. Also exercised by cases().
export function smokeCases() {
  const qs=range(4,question);
  const a=Object.fromEntries(qs.map(q=>[q.question,'답 '+q.question]));
  return [['Q',qs],['A',a,qs],['M',a,Object.fromEntries(Object.entries(a).reverse())],
    ['S',schema(props,Object.keys(props))],['E',form(fields)]];
}
