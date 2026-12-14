import {readFileSync,writeFileSync} from 'node:fs';
import {stripTypeScriptTypes} from 'node:module';
import {cases,smokeCases} from './generator.mjs';

const load = path => readFileSync(process.argv[2]+'/src/'+path+'.ts','utf8').replace(/^import .*$/gm,'');
const source = load('logic/elicitation')+'\n'+load('backend/approval-shapes');
const api = Function('"use strict";\n'+stripTypeScriptTypes(source).replace(/^export /gm,'')+
  '\nreturn {plain, validQuestions,validAnswers,sameAnswers,parseElicitationSchema,validElicitation};')();

const str = s=>s===undefined?'-':'s'+Buffer.from(s).toString('hex');
const bit = v=>+v;
const num = n=>{
  if(n===undefined) return '-';
  const buf=Buffer.alloc(8);
  buf.writeDoubleBE(n);
  return buf.toString('hex');
};
const list = (a,encode)=>[a.length,...a.flatMap(encode)];
const answers = a=>a===undefined?[0]:[1,...list(Object.entries(a),([k,v])=>[str(k),str(v)])];
const questions = qs=>list(qs,q=>[str(q.question),str(q.header),bit(q.multiSelect),
  ...list(q.options,o=>[str(o.label),str(o.description)])]);

// Breadth-first typed JSON decode. No approval-specific keys or decisions.
function document(root) {
  const nodes=[['',root]], out=[];
  for(let i=0;i<nodes.length;i++){
    const [key,v]=nodes[i];
    out.push(str(key));
    if(v===null) out.push('N');
    else if(typeof v==='boolean') out.push('B',bit(v));
    else if(typeof v==='number') out.push('D',num(v));
    else if(typeof v==='string') out.push('T',str(v));
    else {
      const lo=nodes.length;
      nodes.push(...(Array.isArray(v)?v.map(x=>['',x]):Object.entries(v)));
      out.push(Array.isArray(v)?'A':'O',lo,nodes.length);
    }
  }
  return [nodes.length,...out];
}
const initial = v=>v===undefined?['-']:typeof v==='boolean'?['B',bit(v)]:
  typeof v==='number'?['D',num(v)]:typeof v==='string'?['T',str(v)]:['A',...list(v,str)];
function field(f){
  return [str(f.name),str(f.label),str(f.description),bit(f.required),str(f.type),
    ...list(f.options??[],o=>[str(o.value),str(o.label)]),str(f.format),
    ...[f.minLength,f.maxLength,f.minimum,f.maximum,f.minItems,f.maxItems].map(num),...initial(f.default)];
}
function expected(id,x,y){
  switch(id){
    case 'P':return +api.plain(x);
    case 'Q':return +api.validQuestions(x);
    case 'A':return +api.validAnswers(y,x);
    case 'M':return +api.sameAnswers(x,y);
    case 'S':{
      const fs=api.parseElicitationSchema(x);
      return fs===undefined?'-':list(fs,field).join(' ');
    }
    case 'E':{
      try {return +api.validElicitation(x);}
      catch(e){if(e instanceof TypeError) return 'TypeError'; throw e;}
    }
  }
}
function input(id,x,y) {
  const args=id==='M'?[...answers(x),...answers(y)]:[...document(x),...(id==='A'?questions(y):[])];
  return [id,...args].join(' ');
}
const inputs=[],oracle=[],examples=[],smoke=smokeCases().map(c=>input(...c));
const json=x=>x===undefined?undefined:JSON.parse(JSON.stringify(x));
for(const [id,a,b] of cases()){
  const x=json(a),y=json(b);
  inputs.push(input(id,x,y));
  oracle.push(id+' '+expected(id,x,y));
  examples.push(JSON.stringify([id,x,y]));
}
for(const [name,rows] of Object.entries({inputs,oracle,examples,smoke}))
  writeFileSync('work/'+name,rows.join('\n')+'\n');
console.log(inputs.length,'cases');
