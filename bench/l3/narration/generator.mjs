import {readFileSync} from 'node:fs';
import {cases as runEnd} from '../runend/generator.mjs';

const at = '2026-12-14T01:00:00Z';
const wire = {key:'demo',args:{value:'테스트'}};
const rules = {files:[{path:'/demo/rule',kind:'project',label:'demo',tokens:2}],app:{version:'demo',chars:5,base:'rules',omitted:['memory'],narration:true},memoryDir:'/demo'};
const turn = {id:'t',createdAt:at,prompt:'synthetic',progress:'',status:'completed',rules,reply:''};
const note = (title,more={})=>({id:'n',kind:'note',title,startedAt:at,status:'completed',...more});
const tool = (more={})=>({id:'x',kind:'tool',title:'작업',startedAt:at,status:'running',...more});
const fullNote = note('제목',{
  action:'read',readPaths:['/demo/a'],titleI18n:wire,detail:'설명 🚀\n› 시작',detailI18n:wire,
  detailItemsI18n:[{raw:'raw',text:wire,label:'demo'}],truncated:true,exitCode:0,durationMs:5,
  diffStat:{added:3,removed:2},searchExempt:true,shellDelegation:'d',titleCut:true,progressOnly:false,
  noteId:'n',asksUser:false,imagePath:'/demo/a.png',sessionId:'s',completedAt:at
});
const url='https://example.invalid/';
const approval = {
  id:'a',attemptId:'p',itemId:'x',kind:'question',command:'demo',commandI18n:wire,
  repeat:{tool:'shell'},allowedFor:'session',allowedBy:'session',raisedToFull:{from:'ask'},
  appAction:{action:'demo',title:'Demo',targets:['synthetic']},
  mcp:{serverId:'m',label:'Demo',slug:'demo',tool:'test'},cwd:'/demo',origin:url,url,scope:'once',
  browserAction:{risks:[],op:'click',origin:url,url},tabId:'tab',reason:'demo',reasonI18n:wire,
  handoffNext:'agent',details:'details',detailsI18n:[wire],
  questions:[{question:'진행?',header:'test',options:[{label:'네',description:'진행'}],multiSelect:false}],
  answers:{test:'네'},elicitation:{serverName:'synthetic',mode:'form',message:'결정',fields:[]},
  action:'accept',content:{test:true},status:'accepted',answeredBy:'user',answeredDevice:'d',answeredFrom:'local',
  answeredAi:{sessionId:'s',turnId:'t'},auto:true,createdAt:at,resolvedAt:at
};
const report='<<<LAIR_REPORT>>>';
const next='<<<LAIR_NEXT>>>';
const memory='<<<LAIR_MEMORY>>>';
const raw='두 줄\n진행 중';
export function* cases(){
  yield {...runEnd().next().value.s.turns[0],rules,reply:'본문. › 처리\n'+report+'\nVerified: done',
    activity:[fullNote,tool(),note('후기',{id:'n2'})],approvals:[approval]};
  yield {id:'old',status:'completed',createdAt:at,prompt:'',progress:''};
  for(const reply of JSON.parse(readFileSync('work/texts.json','utf8'))) yield {...turn,reply};
  for(const status of ['completed','running','failed','interrupted','unknown'])
    for(const rule of [undefined,{}, {app:{}},{app:{narration:false}},rules])
      for(const reply of ['',raw,'  '+raw+'  ','› 끝',raw+'\n› 진척','답\n<plan>\n일\n</plan>']){
        yield {...turn,status,rules:rule,reply,activity:[note(raw),tool()]};
      }
  for(const title of ['질문 ·','질문 · 선택','질문 ·x','질문 준비 중','새로 시작 예약 ·','새로 시작 예약 · 다음',
    '새로 시작 예약 준비 중','계획을 앱에 넘겼어','계획 넘김 준비 중','tool']){
    for(const asksUser of [undefined,false,true]) for(const kind of ['plan','command'])
      for(const noteId of [undefined,'n','other','']) yield {...turn,activity:[note(raw),tool({title,kind,asksUser,noteId})]};
  }
  for(const kind of ['question','elicitation','command']) for(const itemId of ['x','y',undefined,''])
    for(const asksUser of [undefined,false,true]) yield {...turn,activity:[note(raw),tool({asksUser})],approvals:[{kind,itemId}]};
  for(const group of [
    [],[tool()],[tool({kind:'reasoning'}),tool({kind:'notice'})],[tool({noteId:'other'})],
    [tool({noteId:'n'}),tool({asksUser:true})],[tool({asksUser:true}),tool({noteId:'n'})],
    [tool(),tool({noteId:'n',asksUser:true})],[tool({noteId:'n'}),tool({noteId:'n',asksUser:true})],
    [note('다음',{id:'next'}),tool()],[tool(),note('복제')],[tool(),note('› 작업',{progressOnly:true})]
  ]) for(const props of [{},{truncated:true},{progressOnly:true},{detail:raw},{detail:''},{detail:' \n› \n› 진행\n두번째'}])
    for(const reply of ['',raw,'답']) yield {...turn,reply,activity:[note(raw,props),...group]};
  for(const text of ['', ' ', '\uFEFF','\u0085','a\nb\nc\nd','a\nb\nc\nd\ne','› 처리','본문. › 처리',
    ...[399,400,401].flatMap(n=>['한'.repeat(n),'🐈'.repeat(199)+'x'.repeat(n-398),'e\u0301'.repeat(199)+'가'.repeat(n-398)])]){
    yield {...turn,reply:text,activity:[note(text),tool()]};
  }
  const blocks=['<plan>','</plan>','<pl','</pla','<','<<','<<<','<<< LAIR_','<<<<<<< HEAD','</<<<LAIR_NEXT',
    '🚀🚀<<< LAIR_MEMORY','🚀🚀x<<<LAIR_MEMORY','\uFEFF'+report,'~~~\n'+memory+'\n~~~',
    '```ts\n'+next+'\n```\n<plan>\n계획\n</plan>', '<<< LAIR_NEXT >\r\n- x\r\n\r\n2. y\r\n# end',
    '<<<LAIR_MEMORY>>>\n  **global**: yes\nproject[~x]: y\nLAIR_MEMORY\nkeep',
    memory+'\n• 전역: 저장\n규칙：테스트\n\n남김', report+'\n\n앞\n\n뒤\n**확인 못 함** ： ok\n- more\n남김',
    report+'\nno\nlabel\ntext\nVerified: stay',next+'\n<br>\n• “한글”\n\n- x\n\n- x\n\n- stay',
    next+'\n1. A<br/>B\n\n2. C\n`code`',next+'\n# title',next+'\n###　header',next+'\n</br>',
    report+'\nVerified: yes\n'+report+'\nremaining: 두번째\n'+next+'\n칩\n'+memory+'\nsession: x',
    ...[29,30,31].map(n=>next+'\n'+'🌍'.repeat(n)),...[59,60,61].map(n=>report+'\n'+'🌍'.repeat(n)+'\nVerified: x')];
  for(const d of [next,report,memory,'<plan>','</plan>']) for(let i=1;i<=d.length;i++) blocks.push(d.slice(0,i));
  for(const block of blocks) for(const prefix of ['','답\r\n문장\n','› 진행\n','~~~\n']){
    const reply=prefix+block;
    yield {...turn,reply,activity:[note(reply,{truncated:true})]};
    yield {...turn,reply,rules:undefined};
  }
  // Cross updates to one turn, including partial markers and delimiters.
  let chunk='';
  for(const scalar of '한글 e\u0301🚀. › 진행\n결과\r\n<plan>\n작업\n</plan>\n› 끝\n'+report+'\nVerified: okay'){
    chunk+=scalar;
    yield {...turn,status:'running',reply:chunk,activity:[note('기록'),tool(),note('› 진행',{id:'m',progressOnly:true})]};
  }
  // Mixed blocks can end at different places in visibleReply and splitReply.
  let seed=20261214;
  const pick=a=>a[Math.floor((seed=(Math.imul(seed,1664525)+1013904223)>>>0)/2**32*a.length)];
  const lines=['', '  ', '　', '› ', '› 작업', '공개', '일. › 진행', '```js','```','~~~','</pl','<plan>','</plan>',
    '1. a', '1)　한국어','- <br>', '• “🐈”', '*   ', '＜', '#### title', '`code`', 'rules: a', 'conversation: b',
    'global [~tomorrow]: keep', '**확인못함**： y', '**Verified**: a', '- Next', 'Remaining:', 'LAIR_MEMORY',
    next,report,memory,'<<<LAIR_M','</'+report,'<<< LAIR_NEXT >','<b>','\u2028','\uFEFF','x'.repeat(121)];
  for(let i=0;i<1200;i++){
    const body=Array.from({length:12},()=>pick(lines)).join(pick(['\n','\r\n','\n']));
    const reply=pick([body,'','› 마지막','본문. › 작업']);
    yield {...turn,reply,activity:[note(body,{truncated:!!(i%2)}),tool({noteId:pick(['n',undefined])}),
      note(pick(lines),{id:'tail',progressOnly:i%3===0})]};
  }
  yield {...turn,reply:'\n'.repeat(65536)};
  for(const matched of [false,true]){
    const activity=[note(raw),...Array.from({length:32},(_,i)=>tool({id:'tool'+i,noteId:'n'}))];
    const approvals=Array.from({length:64},(_,i)=>({kind:'question',itemId:'other'+i}));
    if(matched) approvals.at(-1).itemId='tool31';
    yield {...turn,activity,approvals};
  }
  for(const reply of ['한국어 e\u0301📎'.repeat(8192)+'\n› 끝','› 중간\n답. › 후속\n'.repeat(2048),
    'x\n'.repeat(8192)+report+'\nVerified: ok']) yield {...turn,reply,activity:[note(reply,{truncated:true})]};
}
