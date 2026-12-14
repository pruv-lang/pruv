// Synthetic records only. The all-fields stress case deliberately combines
// optional properties that would not normally occur together in one lifecycle.
const assert = require('node:assert/strict')
const fs = require('node:fs')
const date = new Date('2026-12-13T15:20:00Z')
const at = date.toISOString()
const statuses = ['running','waiting-approval','stopping','completed','failed','interrupted','unknown']
const engines = ['codex','claude','agy','grok','opencode','kiro','qwen','gemini','copilot','cursor','lair','custom']
const delegationStates = ['running','completed','failed','timeout','stopped','interrupted','unknown']
const modes = ['research','generate','command','write','check']
const asyncText = '<send_user_message_question_reply>\n[{"question":"Continue?","answer":"Yes"}]\n</send_user_message_question_reply>'
const time = i => new Date(+date+i*60000).toISOString()
const id = i => '00000000-0000-4000-8000-'+String(i).padStart(12,'0')

function basic(i) {
  return {id:id(i),createdAt:time(i),completedAt:time(i+0.5),status:'completed',prompt:'검토 요청 '+(i+1),
    reply:Array.from({length:14},(_,j)=>'한글 문서 처리 결과와 항목별 상세 내역을 확인한다. Monthly results include totals for the region and detailed summary '+j).join('\n')+
      (i%10===0?'\n```ts\nconst x = 42;\n```':''),
    attachments:[],activity:[],approvals:[]}
}
function full(i) {
  const attemptId='attempt-'+i, createdAt=time(i)
  const approval={attemptId,cwd:'/work',createdAt}
  return {...basic(i),attemptId,engineTurnId:'engine-'+i,engineEndId:'end-'+i,settingsTopic:'workspace',
    autoCompactions:[{preTokens:100}],startChoice:{engine:'codex',reason:'limit'},
    requestSource:{message:{kind:'parent',id:'parent',title:'Request'}},sentFrom:{via:'local'},
    appActions:[{id:'action',action:'test',summary:'Synthetic',at,ok:true,auto:false}],
    asyncQuestions:[{id:'async',at,questions:[{title:'Continue?'}]}],
    browser:{actions:1,blocked:0,captures:[{id:'capture',at,url:'https://example.org',width:40,height:30}]},
    attachments:['copy','reference'].map((mode,j)=>({id:'file'+j,name:'A'+j,path:'/work/a`b\n'+j,mode,size:10,createdAt})),
    resultFiles:[{path:'/work/0',source:'changed'},{path:'/work/out',source:'changed'},{path:'/work/result',source:'mentioned'}],
    generated:[{engine:'codex',path:'/work/img.png',at}],execution:{engine:engines[i%10],model:'model-'+i,projectPath:'/work',sandbox:'read-only',approvalPolicy:'on-request'},
    restartAsk:{id:'restart',next:'Next',documents:[],askedAt:at,state:'done'},continuation:'prev',noParentReport:true,
    checkpoint:{key:'checkpoint',dir:'/work'},answerLanguage:{code:'en',name:'English',reason:'setting'},
    copiedFrom:{sessionId:'previous',turnId:'first'},imported:{engine:'codex',tools:1},
    plan:{createdAt,text:'Plan',hash:'1'.repeat(64),source:'answer',status:'pending'},planOf:'plan',reviseOf:'revise',
    engineModels:['model'],costUsd:0.5,
    handoff:{from:['codex',engines[i%engines.length]],chars:12345,mode:'full',turns:2,omitted:0,decisions:1,attachments:1,text:'PRIVATE HANDOFF'},
    relocated:{from:'/old',to:'/work'},delivery:{delegationIds:[id(i+10000)],chars:12,text:'PRIVATE DATA',childIds:[id(i+10000)]},
    rules:{app:{version:'v1',chars:5}},context:{tokens:250,max:4000},
    evidence:{sources:[],items:[],cited:[],unknown:['source']},chatRefs:[{id:'ref',title:'Reference',readAt:at}],
    merged:[{id:'queued',text:'Request',createdAt}],steers:[{id:'steer',createdAt,text:i%2?asyncText:' \n Update\nmore',status:'accepted'}],
    activity:[{id:'a',kind:'note',status:'completed',title:'PRIVATE ACTIVITY',detail:'X'.repeat(500)}],
    approvals:[{...approval,id:'q',kind:'question',status:['accepted','pending','declined','expired'][i%4],
      questions:['First?','Second?'].map(question=>({question,header:'Choice',options:[{label:'Yes',description:'Proceed'}],multiSelect:false})),answers:{'First?':i%2?'Yes':''}},
      {...approval,id:'cmd',kind:'command',status:'accepted',command:'\nshow `file`\nignored'},
      {...approval,id:'edit',kind:'file-change',status:['pending','declined','expired'][i%3]}],
    nativeAgents:[{id:'agent',state:'completed',startedAt:at,result:'PRIVATE AGENT'}],activityDropped:1,
    status:statuses[i%7],progress:'PRIVATE PROGRESS',progressI18n:{key:'progress'},error:'\n error '+i+'\ntrace',errorI18n:{key:'error'},
    failure:'retry-later',failureCause:'overloaded',recovery:{kind:'resume',origin:'a',resumes:1,waits:0,hops:0,overload:0,visited:['a'],accounts:{}},
    autoContinue:{of:'a',round:1},recoveryEnd:'resume-cap',budget:{sessionId:'bench',budgetId:'budget'},
    changes:['added','deleted','renamed','modified'].map((kind,j)=>({path:'/work/'+j,kind,added:4,removed:2})),
    changesDropped:2,suggestions:['Continue'],report:{verified:['Yes\nmore'],unverified:['Maybe'],remaining:['Next']},
    dispatch:'sent',dispatchedAt:at,interruption:'app-exit',unknownResolvedAt:at,persistenceError:'Synthetic',
    usage:{inputTokens:1234567,outputTokens:1000+i,cachedInputTokens:123,cacheWriteTokens:8},
    memory:{state:'sent',chars:4},memoryCandidates:[{key:'a',text:'PRIVATE CANDIDATE',scope:'global'}],memoryAuto:true,
    future:{nested:[null,{'ignored':true}]}}
}

// Read the actual interface and all four inherited field sets from the pinned archive.
function checkFields(root) {
  const turn=full(0), keys=new Set()
  for (const [name,file] of Object.entries({Turn:'contracts',TurnCancelFields:'send-cancel-types',TurnStartChoiceFields:'turn-parts',
    TurnCompactionFields:'turn-parts',RequestSourceFields:'request-source'})){
    const text=fs.readFileSync(root+'/src/shared/'+file+'.ts','utf8').replace(/\/\*[\s\S]*?\*\//g,'')
    const start=text.match(new RegExp('export interface '+name+'\\b[^{]*\\{'))
    let depth=1
    for (const token of text.slice(start.index+start[0].length).matchAll(/[{}]|(\w+)\??\s*:/g)){
      if (token[0]==='{') depth++
      if (token[0]==='}' && !--depth) break
      if (depth===1 && token[1]) keys.add(token[1])
    }
  }
  for (const k of keys) assert.ok(turn[k]!==undefined,'Missing Turn.'+k)
  return keys.size
}

function fixture(name) {
  const session={id:'bench',title:'대화 내보내기',projectPath:'/work',createdAt:at,updatedAt:at,engine:'codex',turns:[]}
  let turns=[],memories=[],legacy=false
  if (name==='product'||name==='full'||name==='rich') {
    const n=name==='rich'?14:5000
    if(name==='product') turns=Array.from({length:n},(_,i)=>({...basic(i),progress:'',usage:null}))
    else {
      turns=Array.from({length:n},(_,i)=>full(i))
      session.queue=[{id:'queued'}]
      session.delegations=turns.map(({id:turnId},i)=>({turnId,createdAt:time(i),id:id(i+10000),mode:modes[i%5],engine:engines[i%10],model:'model',status:delegationStates[i%7],directory:'/work',task:'Task '+i,fullTask:i%2?'Full task\nmore':undefined}))
      session.compactions=turns.map(({id:afterTurnId},i)=>({afterTurnId,trigger:i%2?'manual':'auto',createdAt:time(i),status:i%2?'completed':'custom'}))
      if(name==='rich'){
        session.delegations.push({...session.delegations[0],id:'second',fullTask:'',task:'ignored'})
        session.compactions.push({...session.compactions[0],status:'failed'})
      }
      memories=['\nRemember\nnext','Two']
    }
  } else if (name==='markers') {
    turns=[' a\n<<<LAIR_NEXT>>>\n- chip\n\n- second\n\n# rest','x\r\n<<<LAIR_REPORT>>>\r\nlead\r\nVerified: ok\r\n- test\r\nbody',
      '   ~~~ts\n<<<LAIR_MEMORY>>>\n~~~\n<<<LAIR_MEMORY>>>\nglobal: PRIVATE MEMORY\nkept',
      'a\n<<<LAIR_REPORT>>>\nNot a report','<<< text','  ```js\ncode\u2028','\n\n\nabc\n\n\nz',
      'x\n<<<LAIR_RE','x\n<plan>\nplan\n</plan>\n<<<LAIR_MEMORY>>>\nPRIVATE MEMORY','```\n<<<LAIR_NEXT>>>\n```\n</<<< LAIR_NEXT>>>\nchip',
      ' <pla','x\n<<<LAIR_REPORT>>>\nVerified: one\n<<<LAIR_NEXT>>>\nnext',''].map((reply,i)=>({
        ...basic(i),prompt:i%2?asyncText:'\n\nBody\n\n'+asyncText,reply,status:[7,8,10].includes(i)?'running':'completed'}))
  } else if(name==='questions'){
    const wrap=value=>'<send_user_message_question_reply>\n'+JSON.stringify(value)+'\n</send_user_message_question_reply>'
    const q={question:'What? 한글',answer:'First\n\nSecond',questionItemId:'["ignored"]'}
    turns=[wrap(q),' \t'+wrap([q,{question:'',answer:'예'}])+'\uFEFF',
      'prefix\n\n'+wrap(q)+'\n\n'+asyncText+'\n\nend',wrap([]),wrap([q,{...q,answer:null}]),
      wrap({...q,questionItemId:42}),wrap({answer:'missing'}),wrap(null),asyncText.slice(0,-1),
      asyncText.replace('[{','{bad'),wrap({...q,answer:'```js\nanswer'})].map((prompt,i)=>({
        ...basic(i),prompt,steers:[{id:'s',createdAt:at,text:prompt}],reply:''}))
  } else if(name==='fences'){
    turns=['````md\n```\n<<<LAIR_REPORT>>>\nVerified: visible\n````\n<<<LAIR_REPORT>>>\nVerified: hidden',
      '~~~\r\n<plan>\r\n<<<LAIR_NEXT>>>\r\n~~~\r\n<plan>\r\nkept\r\n</plan>\r\n<<<LAIR_M',
      'a\n\u2003```ts\nx\n\n\n\nend\u00a0','~~~txt\nmessage\n~~~\n<<<LAIR_MEMORY>>>\nglobal: PRIVATE HIDDEN',
      'a\n<<<LAIR_NEXT>>>\n- one\n- two\n\n# body','x\n<<<LAIR_RE','\n\n\n\n','text\r\n\r\n\r\nend\r']
      .map((reply,i)=>({...basic(i),reply,status:i===1?'waiting-approval':i===5?'stopping':'completed'}))
  } else if(name==='clipping'){
    session.title='\uFEFF \n\u2002'+'한'.repeat(299)+'🙂x'
    session.projectPath='a\n`폴더`'
    memories=['\n\u00a0'+'🌊'.repeat(500)+'끝','각'.repeat(1001)+' \n']
    turns=[-1,0,1].map((delta,i)=>{
      const text=n=>'\t\n\uFEFF '+'한'.repeat(n+delta)+'🙂\nignored'
      const question=text(300)
      return {...basic(i),error:text(1000),steers:[{id:'s',createdAt:at,text:text(2000)}],
        approvals:[{kind:'question',status:'accepted',questions:[{question}],answers:{[question]:text(500)}},
          {kind:'command',status:'declined',command:'`'+text(300).trim()}],reply:'\u0085\n\uFEFF'}
    })
  } else if(name==='numbers'){
    const counts=[0,1,999,1000,1001,999999,1000000,1000000000,Number.MAX_SAFE_INTEGER]
    turns=counts.map((chars,i)=>({...basic(i),reply:'',usage:{inputTokens:chars,outputTokens:counts.at(-1-i)},
      handoff:{from:engines,chars},execution:{engine:engines[i],model:'x'}}))
  } else if(name==='partial'){
    turns=statuses.map((status,i)=>({id:id(i),status,createdAt:at,prompt:'',reply:i%2?'':' \n'}))
  } else if(name==='dates'){
    turns=['2000-02-29T00:00:00.012345+09:00','1999-12-31T23:59:59.5-03:30',
      '1969-12-31T23:59:59Z','2024-03-01T00:01:00+14:00','not a date',''].map((createdAt,i)=>({
        ...basic(i),createdAt,completedAt:createdAt,reply:''}))
  } else if(name==='old'){
    legacy=true
    const minimal={id:'legacy',status:'completed',prompt:'Old',reply:'Text',createdAt:at}
    turns=[minimal,{...minimal,id:'v9',estimatedCostUsd:1,attachments:[]},
      {...minimal,id:'v16',memory:{state:'sent'},memoryCandidates:[],progress:'',usage:null},
      {...minimal,id:'v23',recoveryEnd:'wait-used',failureCause:'overloaded',status:'interrupted',reply:''},
      {...minimal,id:'v48',approvals:full(1).approvals,activity:full(1).activity,delivery:full(1).delivery}]
  } else if(name==='versions'){
    // Representative turn projections at each storage version. Unrelated table
    // migrations leave the projection unchanged. v9 moved embedded turns as-is.
    for(let version=1;version<=68;version++){
      const row={id:id(version),createdAt:at,prompt:'Format '+version,reply:'Stored',status:'completed'}
      if(version>=8) row.steers=[{id:id(0),createdAt:at,text:'Earlier',status:'accepted'}]
      if(version>=9) Object.assign(row,{progress:'',usage:null,activity:[],approvals:[]})
      if(version>=16) Object.assign(row,{memory:{state:'sent'},memoryCandidates:[]})
      if(version>=23) Object.assign(row,{recoveryEnd:'wait-used',failureCause:'overloaded'})
      if(version>=25) row.execution={engine:'kiro',model:'old'}
      if(version>=44) row.budget={sessionId:'bench',budgetId:'budget'}
      if(version>=49) row.approvals=full(version).approvals
      turns.push(row)
    }
  } else if(name==='edges'){
    session.title=' \n'+'x'.repeat(299)+'🌈'
    session.noFolder=true
    delete session.engine
    turns=[{...basic(0),id:'old "key"',prompt:' \t',reply:' ',error:'x'.repeat(1001),completedAt:'invalid'},
      {...basic(1),reply:'\uFEFF \n',prompt:'   ```\n\n\nhi',usage:{inputTokens:0,outputTokens:0},approvals:[{kind:'question',status:'pending',questions:[]}]},
      {...basic(2),prompt:'a\nb',reply:'z',createdAt:'1960-03-01T23:00:00Z',extra:'opaque',execution:{engine:'custom'}}]
  } else if(name==='patches'){
    turns=[{},{progress:''},{usage:null},{progress:'',usage:null}].map((values,i)=>({...basic(i),...values}))
  } else if(name==='empty'){session.title=' \n';session.projectPath='a`b\nc'}
  else throw Error(name)
  return {session,turns,memories,legacy,date}
}
module.exports={fixture,checkFields}
