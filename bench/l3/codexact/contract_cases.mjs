// EngineEvent is the *output* union. It must not be replayed as a new tool call.
// Mix complete output records between valid raw notifications as negative inputs.
export function contractEvents(){
  const at='2023-11-14T22:13:20.000Z', path='/work/한글.md', id='synthetic';
  const wire={key:'wireWork.activity.stepsDone',args:{done:1,total:1}};
  const changes=[{path,kind:'modified',added:3,removed:2}];
  return [
    {kind:'thread',threadId:id},{kind:'compacted',done:{preTokens:512}},{kind:'turn',turnId:id},
    {kind:'browser-tools'},{kind:'steered',id,messageId:'a'},{kind:'steer-cancelled',id},
    {kind:'engine-mark',id},{kind:'rewound'},{kind:'reply',text:'확인😀'},
    {kind:'async-question',id,text:'?',questions:[{title:'Choose',options:['one','two']}]},
    {kind:'files',paths:[path]},
    {kind:'activity',activity:{id,kind:'command',action:'read',readPaths:[path],status:'completed',title:'synthetic',
      titleI18n:wire,detail:'body',detailI18n:wire,detailItemsI18n:[{raw:'item',text:wire,label:'label'}],
      truncated:true,exitCode:0,durationMs:1,diffStat:{added:1,removed:0},searchExempt:false,shellDelegation:'fixture',
      titleCut:false,progressOnly:false,noteId:'n',asksUser:false,imagePath:'image.png',sessionId:'s',startedAt:at,completedAt:at}},
    {kind:'native-agent',agent:{id,parentThreadId:'root',callId:'c',path:'/root/child',task:'task',
      requestedModel:'a',requestedEffort:'low',model:'b',configuredModel:'c',configuredEffort:'high',
      state:'completed',error:'',result:'ok',resultTruncated:false,hasResult:true,startedAt:at,completedAt:at}},
    {kind:'changes',changes,dropped:1},{kind:'generated-image',path,callId:'c',prompt:'test',home:'/synthetic'},
    {kind:'activity-dropped'},{kind:'rules',files:[{path,kind:'project',label:'fixture',tokens:100}]},
    {kind:'memory-dir',path:'/work/memory'},
    {kind:'limit',status:'allowed_warning',resetsAt:at,windows:[{id,scope:'test',minutes:5,label:'short',
      labelI18n:wire,usedPercent:15,resetsAt:at,resetsText:'soon',checkedAt:at}],
      credits:{hasCredits:true,unlimited:false,balance:'1'},full:false},
    {kind:'progress',text:'ok',i18n:wire},
    {kind:'web',itemId:id,action:'open',query:'match',url:'https://example.org',finalUrl:'https://example.org/a',
      results:[{url:'https://example.org/a',title:'Example',snippet:'sample'}],status:'failed',code:404,error:'Missing'},
  ];
}
