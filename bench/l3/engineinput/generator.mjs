// Only the fields observed by engine-input or by its callback boundary are projected.
const engines = ['codex','claude','agy','grok','opencode','kiro','qwen','gemini','copilot','cursor'];
const names = {ko:'한국어', en:'English', ja:'日本語', zh:'中文'};
const tool = name => ({name, description:'synthetic', inputSchema:{type:'object'},
                      annotations:{readOnlyHint:true}, deferLoading:true});
const restart = tool('restart_and_continue');
const reattached = n => Array.from({length:n}, (_,i) => ({
  id:'file-'+i, name:'사진📎', path:'/fixture/image', mode:'copy', size:42,
  sha256:'1'.repeat(64), createdAt:'2026-12-14T00:00:00Z', origin:'ai'
}));
const plan = (id, text) => ({id, plan:{text, status:'approved', source:'answer'}});
const fullAnswers = {
  chat:'chat-ref', source:'source\n글', memory:'memory🧠', catalog:'catalog',
  stop:'stop', rules:'rules', childActions:true, stopActions:true, restartLong:true,
  pickMemory:true, pickRules:true, pickOutput:true
};
const emptyAnswers = {
  childActions:false, stopActions:false, restartLong:false,
  pickMemory:false, pickRules:false, pickOutput:false
};
const execution = {engine:'codex', folders:['/a', 'C:\\한 글', '/b, c'], outputFolder:'/tmp/결과 🟡'};
const fullSession = {
  parent:{sessionId:'parent/부모'}, settingsAssistant:{fromSessionId:'origin'},
  turns:[{id:'old'}, plan('a','A\n승인💡'), plan('b','B\nrevision'), plan('a','ignored')]
};
const fullTurn = {
  id:'turn', prompt:'accept\n\n추가 지시:\n  계속해 🧵\nnext\t', planOf:'a', reviseOf:'b',
  noParentReport:true, answerLanguage:{code:'ja',name:'日本語',reason:'setting',changedFrom:'ko'},
  handoff:{text:'handoff'}, relocated:{from:'/old',to:'/새 경로'}, execution,
  delivery:{text:'delivery', chars:8, delegationIds:['fixture'], childIds:['child']}
};
const spaces = '\t\n\v\f\r \u00a0\u1680\u2000\u2001\u2002\u2003\u2004\u2005\u2006\u2007\u2008\u2009\u200a\u2028\u2029\u202f\u205f\u3000\ufeff';
const long = '긴 글🧪\n'.repeat(8192);

export function* cases() {
  for (const language of ['ko','en']) {
    const make = (turn={}, session={}, answers={}, request={}) => ({
      request:{language, mode:'plan', participantRun:false, appTools:[tool('other'),restart],
        reattached:reattached(2), resumeThreadId:'thread', session:{...fullSession,...session},
        turn:{...fullTurn,...turn}, ...request},
      answers:{...fullAnswers,...answers}
    });
    yield make();
    // A single visible block must have no leading or trailing separator.
    for (const slot of ['handoff','relocated','folders','output','delivery','mode','chat','source',
                        'memory','catalog','restart','stop','rules','child','answer','attachments']) {
      const turn = {id:'t',prompt:'x'};
      const session = {turns:[]};
      const request = {turn,session,language,participantRun:false,mode:'execute',reattached:[]};
      const answers = {...emptyAnswers};
      if (slot in fullAnswers) answers[slot] = fullAnswers[slot];
      if (['handoff','relocated','delivery'].includes(slot)) turn[slot] = fullTurn[slot];
      if (slot === 'mode') request.mode = 'research';
      if (slot === 'output') {
        turn.execution = {engine:'codex',outputFolder:'/a'};
        answers.pickOutput = true;
      }
      if (slot === 'folders') turn.execution = {engine:'codex',folders:['']};
      if (slot === 'memory') answers.pickMemory = true;
      if (slot === 'rules') answers.pickRules = true;
      if (slot === 'stop') answers.stopActions = true;
      if (slot === 'catalog') session.settingsAssistant = {};
      if (slot === 'restart') { request.appTools = [restart]; answers.restartLong = true; }
      if (slot === 'child') { session.parent = {sessionId:'p'}; answers.childActions = true; }
      if (slot === 'answer') turn.answerLanguage = fullTurn.answerLanguage;
      if (slot === 'attachments') request.reattached = reattached(1);
      yield {request,answers};
    }
    for (const mode of ['execute','research','plan']) {
      // Old sessions and a request before the folder and child fields.
      for (const turn of [{id:'old',prompt:''},{id:'old',prompt:'old',execution:{engine:'codex'}},
        {id:'old',prompt:'',delivery:{delegationIds:['d'],chars:2,text:'전달'}},
        {id:'old',prompt:'',delivery:{delegationIds:['d'],chars:2}}]) {
        yield {request:{language,mode,turn,session:{turns:[]},participantRun:false,reattached:[]},
               answers:emptyAnswers};
      }
      for (const participantRun of [true,false]) {
        for (const engine of [...engines,'','unknown',undefined]) {
          for (const rules of [undefined,'','rules🌐']) {
            for (let bits=0; bits<8; bits++) {
              yield make({execution:engine === undefined ? undefined : {...execution,engine}},
                {}, {rules, pickMemory:!!(bits&1), pickOutput:!!(bits&2), pickRules:!!(bits&4)},
                {mode,participantRun,resumeThreadId:bits&2 ? 'resume' : undefined});
            }
          }
        }
        for (const code of Object.keys(names)) {
          for (const changedFrom of ['en','',undefined]) {
            yield make({answerLanguage:{name:names[code],code,changedFrom}}, {}, {}, {mode,participantRun});
          }
        }
        yield make({answerLanguage:undefined},{},{},{mode,participantRun});
      }
      for (const planOf of ['a','b','missing','old','',undefined]) {
        for (const reviseOf of ['a','b','missing','old','',undefined]) {
          yield make({planOf,reviseOf,prompt:'revise\n수정 💬'}, {}, {}, {mode});
          yield make({planOf,reviseOf,prompt:''}, {turns:[{id:'old'},plan('old','skip'),plan('a',''),plan('b','  '),plan('','skip')]}, {}, {mode});
        }
      }
    }
    for (const head of ['추가 지시:', 'Additional instructions:']) {
      for (const prefix of ['','a\n','🙂\n\n','\n\n','\n\n\n','a\r\n\r\n','x\n\n ','x','a\0\n\n']) {
        for (const body of ['','\n','\r\nextra','\n  x  ','\n' + spaces,'\n\u0085x\u0085','\nfirst\n\n추가 지시:\nsecond']) {
          yield make({prompt:prefix+head+body});
        }
      }
      for (const c of spaces) yield make({prompt:head+'\n'+c+'😀\n한국어'+c});
      yield make({prompt:long+'\n\n'+head+'\n'+long});
    }
    for (const delivery of [undefined,{},{text:''},{text:'result'}]) {
      for (const prompt of ['',' \t\n', spaces, '\u0085','\u200b','next']) {
        for (const appTools of [undefined,[],[tool('restart_and_continue ')],[restart],[restart,restart]]) {
          for (const restartLong of [false,true]) {
            yield make({delivery,prompt,planOf:undefined,reviseOf:undefined},{},{restartLong},{appTools});
          }
        }
      }
    }
    for (let bits=0; bits<64; bits++) {
      yield make({noParentReport:!!(bits&1)}, {
        parent:bits&2 ? {sessionId:'P'} : undefined, settingsAssistant:bits&4 ? {} : undefined
      }, {childActions:!!(bits&8), stopActions:!!(bits&16)}, {participantRun:!!(bits&32)});
    }
    for (const value of ['',undefined,' ','\0','두\n줄🌙']) {
      for (const key of ['chat','source','memory','catalog','stop','rules']) yield make({}, {}, {[key]:value});
      yield make({handoff:{text:value},delivery:{text:value},relocated:undefined,answerLanguage:undefined,
        execution:{engine:'codex',folders:[],outputFolder:value}}, {parent:undefined},
        {chat:value,source:value,memory:value,catalog:value,stop:value,rules:value},
        {mode:'execute',appTools:[],reattached:[]});
    }
    yield make({id:'',prompt:'',planOf:'',reviseOf:'',handoff:{text:''},delivery:{text:''},
      relocated:{from:'',to:''},execution:{engine:'',folders:['','',''],outputFolder:''},
      answerLanguage:{name:'',code:'',changedFrom:''}}, {parent:{sessionId:''},turns:[plan('','')]},
      {chat:'',source:'',memory:'',catalog:'',stop:'',rules:''},{appTools:[tool('')],resumeThreadId:''});
    for (const n of [0,1,9,10,99,100,1024]) yield make({}, {}, {}, {reattached:reattached(n)});
    yield make({prompt:long,planOf:undefined,reviseOf:undefined},{},{memory:long});
    yield make({}, {turns:[...Array.from({length:256},(_,i)=>({id:String(i)})),plan('a',long)]});
  }
}
